//! The drawing area in a 3D view (VPOINT, 3DORBIT, VSCURRENT; docs/solids.md, S4).
//!
//! Model space is projected orthographically along the engine's [`View3d`] and painted with
//! egui's painter: 2D objects lie on the XY plane, solids are drawn from their look (edges and
//! triangle mesh). Wireframe draws every edge; the shaded styles draw the faces into a picture that
//! keeps the nearest one at each pixel, and over it the edges and silhouettes a viewer sees, tested
//! against the faces in front of them. X-Ray's see-through faces are filled back to front.
//!
//! Input here: the wheel zooms, the middle button pans, Shift + middle button orbits (and the
//! left button while 3DORBIT runs); a double click of the middle button fits the model. A click picks the front-most solid (or a 2D object) for a
//! selection prompt or the selection, and a point on the XY plane for a point prompt.

use std::collections::HashMap;
use std::sync::Arc;

use draftcraft_color::Rgb;
use draftcraft_doc::{Drawing, EntityKind, EntityStore, Handle, Insert, MAX_BLOCK_DEPTH, Solid3d, Space};
use draftcraft_engine::view3d::{View3d, VisualStyle, tilted};
use draftcraft_engine::{Input, SubObject};
use draftcraft_geom::{Mat3, Mat4, Vec2, Vec3};
use draftcraft_render::wire3d::{Placement, Wire3d};
use draftcraft_render::{Kind, Within};
use egui::{Color32, ColorImage, Mesh, Pos2, Rect, Shape, Stroke, TextureHandle, TextureOptions, pos2};

use crate::CadApp;
use crate::theme::Tokens;

mod gizmo;
mod grid;

/// The most 2D segments, solid edge segments and triangles a scene keeps (the screen stays
/// responsive; past them the rest is left out).
const MAX_SEGMENTS: usize = 400_000;
const MAX_TRIANGLES: usize = 300_000;
/// Screen grid cell for the visibility test, in points.
const CELL: f32 = 24.0;
/// Degrees of orbit per point of mouse movement.
pub(super) const ORBIT_PER_POINT: f64 = 0.4;

/// A triangle of a solid, in the drawing.
#[derive(Clone, Copy)]
struct Tri {
    p: [Vec3; 3],
    /// Outward unit normal (zero for a degenerate triangle).
    n: Vec3,
    solid: u32,
}

/// What a solid draws in: its colour, whether colour 7 follows the background.
#[derive(Clone, Copy)]
struct SolidInfo {
    handle: Handle,
    color: Rgb,
    aci7: bool,
}

/// A line segment in the drawing: from a 2D object (`solid == None`) or a solid's edge.
#[derive(Clone, Copy)]
struct Seg {
    a: Vec3,
    b: Vec3,
    color: Rgb,
    aci7: bool,
    solid: Option<u32>,
    handle: Handle,
}

/// Model space ready to project: built once per drawing revision.
pub(crate) struct Scene {
    key: (u64, u64),
    segs: Vec<Seg>,
    /// 2D fills (hatches, solids, wide polylines, outline text) on the XY plane.
    fills: Vec<([Vec3; 3], Rgb, bool)>,
    tris: Vec<Tri>,
    solids: Vec<SolidInfo>,
    /// Mesh edges inside one face of a solid, with the two triangles beside them: drawn as a
    /// silhouette when one triangle faces the viewer and the other does not.
    smooth: Vec<(Vec3, Vec3, u32, u32)>,
    /// Where the 3D object snaps can land (3DOSNAP).
    snaps: Vec<super::snap3d::Snap3>,
}

fn rgb(c: Color32) -> Rgb {
    Rgb(c.r(), c.g(), c.b())
}

fn display(c: Rgb, aci7: bool, bg: Rgb) -> Rgb {
    if !aci7 {
        return c;
    }
    let light = u32::from(bg.0) * 299 + u32::from(bg.1) * 587 + u32::from(bg.2) * 114 > 128_000;
    if light { Rgb(0, 0, 0) } else { Rgb(255, 255, 255) }
}

/// Most block references (array cells included) followed to find the solids inside blocks.
const MAX_INSERT_VISITS: usize = 100_000;

/// A block reference's 3D transform for one cell of its array: its plan transform, with its
/// insertion height and Z scale, stood up on the reference's own plane when that is tilted (a box
/// on a wall: its position is kept in the plane's coordinates, as DXF's OCS has it).
fn insert_matrix(ins: &Insert, normal: Vec3, base: Vec3, col: u32, row: u32) -> Mat4 {
    let (dx, dy) = (f64::from(col) * ins.col_spacing, f64::from(row) * ins.row_spacing);
    let (s, c) = ins.rotation.sin_cos();
    let at = ins.insert.xy() + Vec2::new(dx * c - dy * s, dx * s + dy * c);
    let t = Mat3::translate(at)
        .then_before(Mat3::rotate(ins.rotation))
        .then_before(Mat3::scale(ins.scale.x, ins.scale.y))
        .then_before(Mat3::translate(-base.xy()));
    let mut m = Mat4::from_mat3(&t);
    m.m[2][2] = ins.scale.z;
    m.m[2][3] = ins.insert.z - ins.scale.z * base.z;
    if tilted(normal) { Mat4::ocs(normal).mul(&m) } else { m }
}

/// Whether block `name` holds 3D solids, itself or in the blocks it references.
fn block_has_solids(d: &Drawing, name: &str, depth: usize, memo: &mut HashMap<String, bool>) -> bool {
    let key = name.to_ascii_lowercase();
    if let Some(v) = memo.get(&key) {
        return *v;
    }
    // Cut a cycle short while it is being looked at.
    memo.insert(key.clone(), false);
    let Some(b) = d.block(name) else { return false };
    let has = depth < MAX_BLOCK_DEPTH
        && b.entities.iter().any(|e| match &e.kind {
            EntityKind::Solid3d(_) => true,
            EntityKind::Insert(i) => block_has_solids(d, &i.block, depth + 1, memo),
            _ => false,
        });
    memo.insert(key, has);
    has
}

/// The solids of `st` placed by `m`, each with the handle that selects it: its own at the top,
/// the outermost block reference's inside blocks (nested to [`MAX_BLOCK_DEPTH`]). Each comes with
/// its colour and whether that is colour 7; one the plan view doesn't show (hidden, or on a layer
/// that is off or frozen) is left out, and so is everything in a block reference it doesn't show.
#[allow(clippy::too_many_arguments)]
fn collect_solids(
    d: &Drawing,
    st: &EntityStore,
    m: Option<Mat4>,
    top: Option<Handle>,
    within: &Within,
    depth: usize,
    visits: &mut usize,
    memo: &mut HashMap<String, bool>,
    out: &mut Vec<(Handle, Solid3d, (Rgb, bool))>,
) {
    for e in st.iter().filter(|e| matches!(e.kind, EntityKind::Solid3d(_) | EntityKind::Insert(_))) {
        let Some(color) = within.shown(d, e) else { continue };
        match &e.kind {
            EntityKind::Solid3d(so) => {
                let mut so = so.clone();
                if let Some(m) = &m {
                    so.placement = m.mul(&so.placement);
                }
                out.push((top.unwrap_or(e.handle), so, color));
            }
            EntityKind::Insert(ins) if depth < MAX_BLOCK_DEPTH && block_has_solids(d, &ins.block, depth, memo) => {
                let Some(b) = d.block(&ins.block) else { continue };
                let inner = within.inside(d, e);
                for row in 0..ins.rows.max(1) {
                    for col in 0..ins.cols.max(1) {
                        *visits += 1;
                        if *visits > MAX_INSERT_VISITS {
                            return;
                        }
                        let here = insert_matrix(ins, e.common.extrusion, b.base, col, row);
                        let m = m.as_ref().map_or(here, |outer| outer.mul(&here));
                        collect_solids(d, &b.entities, Some(m), Some(top.unwrap_or(e.handle)), &inner, depth + 1, visits, memo, out);
                    }
                }
            }
            _ => {}
        }
    }
}

/// `d` without the solids inside its blocks, for the flat part of the 3D view (those solids are
/// drawn in 3D); `None` when no block holds one.
fn without_block_solids(d: &Drawing) -> Option<Drawing> {
    let names: Vec<String> =
        d.blocks.iter().filter(|(_, b)| b.entities.iter().any(|e| matches!(e.kind, EntityKind::Solid3d(_)))).map(|(k, _)| k.clone()).collect();
    if names.is_empty() {
        return None;
    }
    let mut c = d.clone();
    for n in names {
        if let Some(b) = c.blocks.get_mut(&n) {
            let hs: Vec<Handle> = b.entities.iter().filter(|e| matches!(e.kind, EntityKind::Solid3d(_))).map(|e| e.handle).collect();
            let b = Arc::make_mut(b);
            for h in hs {
                b.entities.remove(h);
            }
        }
    }
    Some(c)
}

impl Scene {
    fn build(d: &Drawing, key: (u64, u64)) -> Scene {
        let flat = without_block_solids(d);
        let list = draftcraft_render::build(flat.as_ref().unwrap_or(d), &Space::Model, &draftcraft_render::Options::default());
        let mut colors: HashMap<Handle, (Rgb, bool)> = HashMap::new();
        for p in &list.prims {
            colors.entry(p.handle).or_insert((p.color, p.aci7));
        }
        let mut scene =
            Scene { key, segs: Vec::new(), fills: Vec::new(), tris: Vec::new(), solids: Vec::new(), smooth: Vec::new(), snaps: Vec::new() };
        let mut solid_handles = std::collections::HashSet::new();
        let mut placed: Vec<(Handle, Solid3d, (Rgb, bool))> = Vec::new();
        if let Some(st) = d.space(&Space::Model) {
            let (mut visits, mut memo) = (0usize, HashMap::new());
            collect_solids(d, st, None, None, &Within::default(), 0, &mut visits, &mut memo, &mut placed);
        }
        {
            for (handle, so, color) in &placed {
                let (handle, (color, aci7)) = (*handle, *color);
                if d.space(&Space::Model).and_then(|st| st.get(handle)).is_some_and(|e| matches!(e.kind, EntityKind::Solid3d(_))) {
                    solid_handles.insert(handle);
                }
                let Ok(index) = u32::try_from(scene.solids.len()) else { break };
                scene.solids.push(SolidInfo { handle, color, aci7 });
                for wire in &so.look.wires {
                    for w in wire.windows(2) {
                        if let [a, b] = w
                            && scene.segs.len() < MAX_SEGMENTS
                        {
                            scene.segs.push(Seg { a: so.world(*a), b: so.world(*b), color, aci7, solid: Some(index), handle });
                        }
                    }
                }
                // Weld corners by position, so triangles of one face find their neighbours even
                // when the mesh repeats corners.
                let mut edges: HashMap<([i64; 3], [i64; 3]), (u32, u32)> = HashMap::new();
                let mut snap_faces: Vec<([Vec3; 3], u32)> = Vec::new();
                let quant = |p: Vec3| {
                    let q = |v: f64| (v * 1e7).round() as i64;
                    [q(p.x), q(p.y), q(p.z)]
                };
                for (t, face) in so.look.triangles.iter().zip(so.look.tri_face.iter().chain(std::iter::repeat(&u32::MAX))) {
                    if scene.tris.len() >= MAX_TRIANGLES {
                        break;
                    }
                    let Some(local) = so.look.triangle(t) else { continue };
                    // Wound to face out, a mirrored solid too.
                    let p = so.world_triangle(local);
                    let n = (p[1] - p[0]).cross(p[2] - p[0]).normalized();
                    let Ok(ti) = u32::try_from(scene.tris.len()) else { break };
                    scene.tris.push(Tri { p, n, solid: index });
                    snap_faces.push((p, *face));
                    for (i, j) in [(0, 1), (1, 2), (2, 0)] {
                        let (a, b) = (quant(p[i]), quant(p[j]));
                        let k = if a < b { (a, b) } else { (b, a) };
                        let entry = edges.entry(k).or_insert((ti, *face));
                        if entry.0 != ti && entry.1 == *face {
                            scene.smooth.push((p[i], p[j], entry.0, ti));
                        }
                    }
                }
                let wires: Vec<Vec<Vec3>> = so.look.wires.iter().map(|w| w.iter().map(|q| so.world(*q)).collect()).collect();
                super::snap3d::solid_snaps(&wires, &snap_faces, &mut scene.snaps);
            }
        }
        // Objects off the XY plane: lifted to their height, or drawn from their own edges and
        // faces (a 3D face or a mesh hides what is behind it, like a solid's faces).
        let mut heights: HashMap<Handle, f64> = HashMap::new();
        let mut stood: HashMap<Handle, Mat4> = HashMap::new();
        let mut spatial: std::collections::HashSet<Handle> = std::collections::HashSet::new();
        if let Some(st) = d.space(&Space::Model) {
            let mut visits = 0usize;
            for e in st.iter() {
                if matches!(e.kind, EntityKind::Solid3d(_)) || !d.is_visible(e) {
                    continue;
                }
                match place(d, e, 0, &mut visits) {
                    Placement::Flat => {
                        if let Some(m) = stood_up(d, e) {
                            stood.insert(e.handle, m);
                        }
                    }
                    Placement::Lifted(z) => {
                        heights.insert(e.handle, z);
                    }
                    Placement::Spatial(w) => {
                        spatial.insert(e.handle);
                        let (color, aci7) = colors.get(&e.handle).copied().unwrap_or((Rgb(255, 255, 255), true));
                        scene.add_wire(e.handle, &w, color, aci7);
                        scene.add_wire_snaps(e, &w);
                    }
                }
            }
        }
        for p in &list.prims {
            if solid_handles.contains(&p.handle) || spatial.contains(&p.handle) {
                continue;
            }
            let z = heights.get(&p.handle).copied().unwrap_or(0.0);
            let plane = stood.get(&p.handle);
            let lift = |q: Vec2| plane.map_or_else(|| q.to3(z), |m| m.apply(q.to3(0.0)));
            let start = usize::try_from(p.start).unwrap_or(usize::MAX);
            let len = usize::try_from(p.len).unwrap_or(0);
            let end = start.saturating_add(len);
            match p.kind {
                Kind::Polyline => {
                    let Some(pts) = list.verts.get(start..end) else { continue };
                    for w in pts.windows(2) {
                        if let [a, b] = w
                            && scene.segs.len() < MAX_SEGMENTS
                        {
                            scene.segs.push(Seg { a: lift(*a), b: lift(*b), color: p.color, aci7: p.aci7, solid: None, handle: p.handle });
                        }
                    }
                }
                Kind::Tris => {
                    let Some(pts) = list.tris.get(start..end) else { continue };
                    for [a, b, cc] in pts.as_chunks::<3>().0 {
                        if scene.fills.len() < MAX_TRIANGLES {
                            scene.fills.push(([lift(*a), lift(*b), lift(*cc)], p.color, p.aci7));
                        }
                    }
                }
                _ => {}
            }
        }
        scene
    }
}

impl Scene {
    /// The 3D snap points of an object drawn in space: the ends of its lines, every corner of
    /// a 3D polyline, and the corners of its faces.
    fn add_wire_snaps(&mut self, e: &draftcraft_doc::Entity, w: &Wire3d) {
        use draftcraft_engine::snap::mode3d;
        let mut push = |p: Vec3, kind: u32| {
            if self.snaps.len() < super::snap3d::MAX_SNAPS && p.is_finite() {
                self.snaps.push(super::snap3d::Snap3 { p, kind });
            }
        };
        if let EntityKind::Polyline3d(pl) = &e.kind {
            for p in &pl.points {
                push(*p, mode3d::VERTEX);
            }
            for s in pl.points.windows(2) {
                push((s[0] + s[1]) * 0.5, mode3d::MIDPOINT);
            }
            return;
        }
        for l in &w.lines {
            if let (Some(a), Some(b)) = (l.first(), l.last()) {
                push(*a, mode3d::VERTEX);
                push(*b, mode3d::VERTEX);
                if l.len() == 2 {
                    push((*a + *b) * 0.5, mode3d::MIDPOINT);
                }
            }
        }
        for f in &w.faces {
            for p in f {
                push(*p, mode3d::VERTEX);
            }
        }
    }

    /// An object drawn from its own edges and faces. With faces it draws like a solid (shaded,
    /// hiding what is behind it); edges alone draw like 2D objects.
    fn add_wire(&mut self, handle: Handle, w: &Wire3d, color: Rgb, aci7: bool) {
        let index = if w.faces.is_empty() {
            None
        } else {
            let Ok(i) = u32::try_from(self.solids.len()) else { return };
            self.solids.push(SolidInfo { handle, color, aci7 });
            Some(i)
        };
        for line in &w.lines {
            for pair in line.windows(2) {
                if let [a, b] = pair
                    && self.segs.len() < MAX_SEGMENTS
                {
                    self.segs.push(Seg { a: *a, b: *b, color, aci7, solid: index, handle });
                }
            }
        }
        if let Some(solid) = index {
            for p in &w.faces {
                if self.tris.len() >= MAX_TRIANGLES {
                    break;
                }
                let n = (p[1] - p[0]).cross(p[2] - p[0]).normalized();
                self.tris.push(Tri { p: *p, n, solid });
            }
        }
    }
}

/// The plane with this normal, `z` along it from the origin, as a placement of its own flat
/// coordinates (DXF's OCS) in the drawing.
fn on_plane(normal: Vec3, z: f64) -> Mat4 {
    let mut lift = Mat4::IDENTITY;
    lift.m[2][3] = if z.is_finite() { z } else { 0.0 };
    Mat4::ocs(normal).mul(&lift)
}

/// Where the plan drawing of a dimension or a block reference on a tilted plane (one drawn on a
/// UCS that stands upright) stands in 3D: the plan draws it in the plane's own
/// coordinates. `None` for everything else.
fn stood_up(d: &Drawing, e: &draftcraft_doc::Entity) -> Option<Mat4> {
    let normal = e.common.extrusion;
    if !tilted(normal) {
        return None;
    }
    match &e.kind {
        // Its definition points are in the drawing's coordinates, its picture in the plane's.
        EntityKind::Dimension(dim) => Some(on_plane(normal, dim.defpt.dot(normal.normalized()))),
        EntityKind::Insert(ins) => {
            let text = d.block(&ins.block).into_iter().flat_map(|b| b.entities.iter()).filter_map(|c| match &c.kind {
                EntityKind::Text(t) => Some(t.insert.z),
                EntityKind::MText(t) => Some(t.insert.z),
                _ => None,
            });
            Some(on_plane(normal, ins.insert.z + ins.scale.z * text.filter(|z| z.is_finite()).fold(0.0, f64::max)))
        }
        _ => None,
    }
}

/// How an object of model space is drawn in 3D. A block reference is lifted to its height when
/// everything in its block lies on the block's XY plane, drawn in 3D when everything in it can
/// be, and left on the XY plane otherwise (its plan drawing keeps its text and fills).
fn place(d: &Drawing, e: &draftcraft_doc::Entity, depth: usize, visits: &mut usize) -> Placement {
    let EntityKind::Insert(ins) = &e.kind else { return draftcraft_render::wire3d::placement(e) };
    let normal = e.common.extrusion;
    let made = block_3d(d, ins, normal, depth, visits);
    // On a tilted plane: from its edges, or its plan drawing stood up there ([`stood_up`]).
    if tilted(normal) {
        return made.and_then(|(_, wire)| wire).filter(|_| ins.attribs.is_empty()).map_or(Placement::Flat, Placement::Spatial);
    }
    let Some((flat, wire)) = made else { return Placement::Flat };
    if flat {
        let z = ins.insert.z;
        return if z.is_finite() && z != 0.0 && ins.attribs.is_empty() { Placement::Lifted(z) } else { Placement::Flat };
    }
    match wire {
        Some(w) if ins.attribs.is_empty() => Placement::Spatial(w),
        _ => Placement::Flat,
    }
}

/// A block reference's contents in 3D: whether all of it lies on its block's XY plane, and its
/// edges and faces placed in the drawing when every object in it can be drawn that way.
fn block_3d(d: &Drawing, ins: &Insert, normal: Vec3, depth: usize, visits: &mut usize) -> Option<(bool, Option<Wire3d>)> {
    let b = d.block(&ins.block)?;
    if depth >= MAX_BLOCK_DEPTH || !ins.scale.z.is_finite() {
        return None;
    }
    let mut flat = true;
    let mut parts: Option<Wire3d> = Some(Wire3d::default());
    for child in b.entities.iter() {
        *visits += 1;
        if *visits > MAX_INSERT_VISITS {
            return None;
        }
        // What the plan view leaves out of the block. Layer 0 is the reference's layer, which shows.
        if !child.common.visible || (child.common.layer != "0" && d.layer(&child.common.layer).is_some_and(|l| !l.visible())) {
            continue;
        }
        let (child_flat, child_wire) = match &child.kind {
            // Solids in blocks are drawn with the solids; attribute definitions don't show.
            EntityKind::Solid3d(_) | EntityKind::AttDef(_) => continue,
            EntityKind::Insert(inner) => {
                let (f, w) = block_3d(d, inner, child.common.extrusion, depth + 1, visits)?;
                (f && inner.insert.z == 0.0 && !tilted(child.common.extrusion), w)
            }
            _ => {
                let f = matches!(draftcraft_render::wire3d::placement(child), Placement::Flat);
                (f, draftcraft_render::wire3d::wire(child))
            }
        };
        flat &= child_flat;
        parts = match (parts, child_wire) {
            (Some(mut all), Some(w)) => {
                all.lines.extend(w.lines);
                all.faces.extend(w.faces);
                Some(all)
            }
            _ => None,
        };
    }
    let cells = usize::try_from(ins.rows.max(1)).unwrap_or(usize::MAX).saturating_mul(usize::try_from(ins.cols.max(1)).unwrap_or(usize::MAX));
    *visits = visits.saturating_add(cells);
    if *visits > MAX_INSERT_VISITS {
        return None;
    }
    let placed = parts.map(|w| {
        let mut out = Wire3d::default();
        for row in 0..ins.rows.max(1) {
            for col in 0..ins.cols.max(1) {
                let m = insert_matrix(ins, normal, b.base, col, row);
                out.lines.extend(w.lines.iter().map(|l| l.iter().map(|p| m.apply(*p)).collect()));
                out.faces.extend(w.faces.iter().map(|f| f.map(|p| m.apply(p))));
            }
        }
        out
    });
    Some((flat, placed))
}

/// The scene for the current drawing, rebuilt when it changes.
fn scene(app: &CadApp, ctx: &egui::Context) -> Option<Arc<Scene>> {
    let st = app.session.state().ok()?;
    let key = (st.uid, st.revision);
    let id = egui::Id::unique("draftcraft-scene3d");
    if let Some(s) = ctx.data(|d| d.get_temp::<Arc<Scene>>(id)).filter(|s| s.key == key) {
        return Some(s);
    }
    let s = Arc::new(Scene::build(&st.doc, key));
    ctx.data_mut(|d| d.insert_temp(id, s.clone()));
    Some(s)
}

/// Screen mapping of a 3D view in `rect`.
#[derive(Clone, Copy)]
struct Proj {
    x: Vec3,
    y: Vec3,
    dir: Vec3,
    center: Vec2,
    scale: f64,
    mid: Pos2,
    /// The eye, when the view is in perspective.
    cam: Option<draftcraft_engine::view3d::Camera>,
}

impl Proj {
    fn new(v: &View3d, rect: Rect) -> Proj {
        let (x, y) = v.axes();
        Proj { x, y, dir: v.dir, center: v.center, scale: f64::from(rect.height()) / v.height.max(1e-12), mid: rect.center(), cam: v.camera() }
    }
    /// How far `p` is in front of the eye, in perspective, kept off zero.
    fn ahead(&self, c: &draftcraft_engine::view3d::Camera, p: Vec3) -> f64 {
        (p.dot(self.dir) - c.depth).max(c.distance * draftcraft_engine::view3d::NEAR)
    }
    /// Where `p` is from the middle of the canvas, in points to the right and up.
    fn offset(&self, p: Vec3) -> Vec2 {
        let mut q = Vec2::new(p.dot(self.x), p.dot(self.y)) - self.center;
        if let Some(c) = &self.cam {
            q = q * (c.distance / self.ahead(c, p));
        }
        q * self.scale
    }
    fn screen(&self, p: Vec3) -> Pos2 {
        let q = self.offset(p);
        pos2(self.mid.x + q.x as f32, self.mid.y - q.y as f32)
    }
    /// Larger is farther. In perspective it is minus the reciprocal of the distance ahead of the
    /// eye, which is what varies evenly across a face on screen.
    fn depth(&self, p: Vec3) -> f64 {
        match &self.cam {
            Some(c) => -1.0 / self.ahead(c, p),
            None => p.dot(self.dir),
        }
    }
    /// A depth tolerance `eps` (in drawing units) in the units of [`Proj::depth`].
    fn depth_eps(&self, eps: f64) -> f64 {
        self.cam.map_or(eps, |c| eps / (c.distance * c.distance))
    }
    /// Whether `p` is in front of the eye (always, in a parallel view).
    fn front(&self, p: Vec3) -> bool {
        self.cam.is_none_or(|c| p.dot(self.dir) - c.depth > c.distance * draftcraft_engine::view3d::NEAR)
    }
    /// Whether a face with outward normal `n` through `p` faces the viewer.
    fn faces(&self, n: Vec3, p: Vec3) -> bool {
        match &self.cam {
            Some(c) => n.dot(p - c.eye) < 0.0,
            None => n.dot(self.dir) < 0.0,
        }
    }
    /// Segment `a`–`b` cut at the near plane of the eye (whole in a parallel view); `None` when
    /// nothing of it is ahead.
    fn clipped(&self, a: Vec3, b: Vec3) -> Option<(Vec3, Vec3)> {
        let Some(c) = &self.cam else { return Some((a, b)) };
        let near = c.distance * draftcraft_engine::view3d::NEAR;
        let (da, db) = (a.dot(self.dir) - c.depth - near, b.dot(self.dir) - c.depth - near);
        match (da > 0.0, db > 0.0) {
            (true, true) => Some((a, b)),
            (false, false) => None,
            (true, false) => Some((a, a + (b - a) * (da / (da - db)))),
            (false, true) => Some((a + (b - a) * (da / (da - db)), b)),
        }
    }
    /// The line of sight through screen position `s`: its origin and unit direction.
    fn ray(&self, s: Pos2) -> (Vec3, Vec3) {
        let q = self.plane(s);
        match &self.cam {
            Some(c) => (c.eye, (self.dir * c.distance + self.x * (q.x - self.center.x) + self.y * (q.y - self.center.y)).normalized()),
            None => (self.x * q.x + self.y * q.y, self.dir),
        }
    }
    /// The view-plane point at screen position `s`.
    fn plane(&self, s: Pos2) -> Vec2 {
        self.center + Vec2::new(f64::from(s.x - self.mid.x), f64::from(self.mid.y - s.y)) * (1.0 / self.scale)
    }
}

/// Front-facing solid triangles binned by screen cell, for "is this point hidden?".
struct Occluders {
    min: Pos2,
    cols: usize,
    rows: usize,
    cells: Vec<Vec<u32>>,
    screen: Vec<[Pos2; 3]>,
    depth: Vec<[f64; 3]>,
    eps: f64,
}

impl Occluders {
    fn new(scene: &Scene, pr: &Proj, rect: Rect, eps: f64) -> Occluders {
        let cols = ((rect.width() / CELL).ceil().max(1.0) as usize).min(512);
        let rows = ((rect.height() / CELL).ceil().max(1.0) as usize).min(512);
        let mut o = Occluders { min: rect.min, cols, rows, cells: vec![Vec::new(); cols * rows], screen: Vec::new(), depth: Vec::new(), eps };
        for t in &scene.tris {
            let s = t.p.map(|p| pr.screen(p));
            let d = t.p.map(|p| pr.depth(p));
            let Ok(i) = u32::try_from(o.screen.len()) else { break };
            o.screen.push(s);
            o.depth.push(d);
            if !pr.faces(t.n, t.p[0]) || !t.p.iter().all(|p| pr.front(*p)) {
                continue; // facing away (a closed solid's front faces hide what it hides), or behind the eye
            }
            let (lo, hi) =
                (s.iter().fold(Pos2::new(f32::MAX, f32::MAX), |a, p| a.min(*p)), s.iter().fold(Pos2::new(f32::MIN, f32::MIN), |a, p| a.max(*p)));
            let Some((c0, r0, c1, r1)) = o.cells_of(lo, hi) else { continue };
            for r in r0..=r1 {
                for c in c0..=c1 {
                    if let Some(cell) = o.cells.get_mut(r * cols + c) {
                        cell.push(i);
                    }
                }
            }
        }
        o
    }
    /// The cell of screen point `p`; `None` outside the grid (off the view) or for a point that
    /// is no point.
    fn cell(&self, p: Pos2) -> Option<(usize, usize)> {
        if !(p.x.is_finite() && p.y.is_finite()) {
            return None;
        }
        let (c, r) = ((p.x - self.min.x) / CELL, (p.y - self.min.y) / CELL);
        if c < 0.0 || r < 0.0 || c >= self.cols as f32 || r >= self.rows as f32 {
            return None;
        }
        Some((c.floor() as usize, r.floor() as usize))
    }
    /// The cells a screen box from `lo` to `hi` covers, cut to the grid; `None` when it lies
    /// wholly off the view (such a triangle hides nothing on screen).
    fn cells_of(&self, lo: Pos2, hi: Pos2) -> Option<(usize, usize, usize, usize)> {
        if !(lo.x.is_finite() && lo.y.is_finite() && hi.x.is_finite() && hi.y.is_finite()) {
            return None;
        }
        let (c0, r0) = ((lo.x - self.min.x) / CELL, (lo.y - self.min.y) / CELL);
        let (c1, r1) = ((hi.x - self.min.x) / CELL, (hi.y - self.min.y) / CELL);
        let (cols, rows) = (self.cols as f32, self.rows as f32);
        if c1 < 0.0 || r1 < 0.0 || c0 >= cols || r0 >= rows {
            return None;
        }
        let at = |v: f32, n: f32| v.floor().clamp(0.0, n - 1.0) as usize;
        Some((at(c0, cols), at(r0, rows), at(c1, cols), at(r1, rows)))
    }
    /// The depth of the nearest front-facing triangle covering screen point `p`, and which.
    fn nearest(&self, p: Pos2) -> Option<(f64, u32)> {
        let (c, r) = self.cell(p)?;
        let mut best: Option<(f64, u32)> = None;
        for &i in self.cells.get(r * self.cols + c)? {
            let (Some(s), Some(d)) = (self.screen.get(i as usize), self.depth.get(i as usize)) else { continue };
            if let Some(z) = depth_in(s, d, p)
                && best.is_none_or(|(b, _)| z < b)
            {
                best = Some((z, i));
            }
        }
        best
    }
    /// Screen point `p` at depth `z` is behind a face.
    fn hidden(&self, p: Pos2, z: f64) -> bool {
        self.nearest(p).is_some_and(|(near, _)| near < z - self.eps)
    }
}

/// The depth at `p` of the screen triangle `s` with corner depths `d`, if `p` is inside it.
fn depth_in(s: &[Pos2; 3], d: &[f64; 3], p: Pos2) -> Option<f64> {
    let [a, b, c] = *s;
    let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    if area.abs() < 1e-9 {
        return None;
    }
    let w0 = ((b.x - p.x) * (c.y - p.y) - (b.y - p.y) * (c.x - p.x)) / area;
    let w1 = ((c.x - p.x) * (a.y - p.y) - (c.y - p.y) * (a.x - p.x)) / area;
    let w2 = 1.0 - w0 - w1;
    let tol = -1e-4;
    (w0 >= tol && w1 >= tol && w2 >= tol).then(|| f64::from(w0) * d[0] + f64::from(w1) * d[1] + f64::from(w2) * d[2])
}

/// A face's colour in `style`, lit from over the viewer's left shoulder.
fn shade(style: VisualStyle, base: Rgb, n: Vec3, pr: &Proj) -> Color32 {
    let light = (pr.dir * -0.75 + pr.y * 0.5 - pr.x * 0.35).normalized();
    let k = n.dot(light).max(0.0);
    let mix = |c: u8, f: f64| (f64::from(c) * f).clamp(0.0, 255.0) as u8;
    match style {
        VisualStyle::ShadesOfGray => {
            let g = (60.0 + 170.0 * k) as u8;
            Color32::from_rgb(g, g, g)
        }
        VisualStyle::Conceptual => {
            // Cool to warm, tinted by the object's colour.
            let t = (1.0 + n.dot(light)) * 0.5;
            let lerp = |cool: f64, warm: f64, c: u8| ((cool + (warm - cool) * t) * 0.6 + f64::from(c) * 0.4).clamp(0.0, 255.0) as u8;
            Color32::from_rgb(lerp(70.0, 235.0, base.0), lerp(90.0, 215.0, base.1), lerp(160.0, 150.0, base.2))
        }
        VisualStyle::XRay => {
            let f = 0.35 + 0.65 * k;
            Color32::from_rgba_unmultiplied(mix(base.0, f), mix(base.1, f), mix(base.2, f), 90)
        }
        _ => {
            let f = 0.3 + 0.7 * k;
            Color32::from_rgb(mix(base.0, f), mix(base.1, f), mix(base.2, f))
        }
    }
}

/// Draw the 3D view and handle its input. Returns false (and does nothing) when the drawing
/// area shows the plan view.
pub(super) fn show(app: &mut CadApp, ui: &mut egui::Ui, rect: Rect, full: Rect, resp: &egui::Response) -> bool {
    let Some(mut v) = app.session.view3d() else { return false };
    let t = Tokens::get();
    let painter = ui.painter_at(rect);

    // ---- input ----
    let (hover, scroll, zoom, mods, middle, primary_down, delta) = ui.input(|i| {
        (
            i.pointer.hover_pos(),
            i.smooth_scroll_delta,
            i.zoom_delta(),
            i.modifiers,
            i.pointer.middle_down(),
            i.pointer.primary_down(),
            i.pointer.delta(),
        )
    });
    // Not over the 3D controls, nor over the command line, which sits on top of the view.
    let inside = hover.is_some_and(|p| rect.contains(p) && !super::view3d_overlay::covers(app, rect, &v, p) && !crate::cmdline::covers(app, full, p));
    // The navigation bar's hand: left-drag pans; Escape puts it down, and only that (the command
    // line, which reads the keys after this, does not also cancel the command with it).
    if super::view3d_overlay::pan_tool(ui.ctx()) && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        super::view3d_overlay::set_pan_tool(ui.ctx(), false);
    }
    let hand = super::view3d_overlay::pan_tool(ui.ctx());
    let running = app.session.running.as_ref().map(|r| r.id.as_str());
    let free_cmd = running == Some("3dforbit");
    let orbiting_cmd = free_cmd || running == Some("3dorbit");
    let pr = Proj::new(&v, rect);
    if inside {
        let steps = f64::from(scroll.y) / 50.0;
        let factor = 1.2f64.powf(steps) * f64::from(zoom);
        if (factor - 1.0).abs() > 1e-6
            && let Some(at) = hover
            && let Some(z) = v.zoomed(factor, pr.plane(at))
        {
            v = z;
        }
        let drag = egui::Vec2::new(delta.x, delta.y);
        if drag != egui::Vec2::ZERO {
            if (middle && mods.shift) || (orbiting_cmd && primary_down && resp.dragged()) {
                let (dx, dy) = (f64::from(drag.x) * ORBIT_PER_POINT, f64::from(drag.y) * ORBIT_PER_POINT);
                // Free: the 3DFORBIT command, or Shift+Ctrl with the middle button.
                let o = if free_cmd || mods.ctrl { free_orbit(ui.ctx(), &v, -dx, -dy) } else { orbit(ui.ctx(), &v, -dx, dy) };
                if let Some(o) = o {
                    v = o;
                }
            } else if (middle || (hand && primary_down && resp.dragged()))
                && let Some(p) = v.panned(Vec2::new(-f64::from(drag.x), f64::from(drag.y)) * (1.0 / pr.scale))
            {
                v = p;
            }
        }
    }
    // A double click of the middle button fits the model in the view, as in the plan view.
    if inside && ui.input(|i| i.pointer.button_double_clicked(egui::PointerButton::Middle)) {
        let _ = app.run("zoom.extents", serde_json::json!({}));
        v = app.session.view3d().unwrap_or(v);
    }
    if app.session.view3d() != Some(v) {
        app.session.set_view3d(Some(v));
        ui.ctx().request_repaint();
    }
    let pr = Proj::new(&v, rect);

    // ---- paint ----
    painter.rect_filled(rect, 0.0, t.canvas);
    // The grid on the UCS's XY plane (F7), behind the model.
    grid::draw(app, ui.ctx(), egui::Id::unique("draftcraft-view3d-grid"), &painter, &pr, rect, &v);
    let Some(scene) = scene(app, ui.ctx()) else { return true };
    if let Some(m) = scene.middle() {
        ui.data_mut(|d| d.insert_temp(pivot_id(), m));
    } else {
        ui.data_mut(|d| d.remove::<Vec3>(pivot_id()));
    }
    let selected: std::collections::HashSet<Handle> = app.session.state().map(|s| s.selection.iter().copied().collect()).unwrap_or_default();
    let highlight = Color32::from_rgb(0x4d, 0xa3, 0xff);
    let key = PaintKey { scene: scene.key, view: v, rect, density: ui.ctx().pixels_per_point(), selection: selection_key(&selected), bg: t.canvas };
    let painted = painted(ui.ctx(), &scene, &key, &pr, &selected, highlight);
    painter.extend(painted.shapes.iter().cloned());
    draw_axes(&painter, &pr, rect, t.text, &app.session.ucs_run_frame().unwrap_or_else(|| app.session.ucs()));
    super::view3d_overlay::show(app, ui, rect, &v, ORBIT_PER_POINT);

    // ---- the move, rotate or scale gizmo on the selection, at the Command prompt ----
    let idle = app.session.running.is_none() && app.session.pending_window.is_none() && !orbiting_cmd && !hand;
    let on_gizmo = gizmo::show(app, ui, &painter, &scene, &pr, hover, inside, &selected, idle);

    // ---- hover: the object a click would pick ----
    let picks = app.session.current_prompt().is_none_or(|p| p.accept.select) && !orbiting_cmd && !hand && !on_gizmo;
    if picks
        && let Some(at) = hover
        && inside
        && let Some(h) = pick(&scene, painted.occ.as_deref(), &pr, at)
        && !selected.contains(&h)
    {
        let hot = Color32::from_rgb(0xff, 0xc8, 0x50);
        for s in scene.segs.iter().filter(|s| s.handle == h) {
            painter.line_segment([pr.screen(s.a), pr.screen(s.b)], Stroke::new(2.0, hot));
        }
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    // ---- 3D object snaps ----
    let wants_point = app.session.current_prompt().is_some_and(|p| p.accept.point && !p.accept.select);
    let prompt = app.session.current_prompt();
    let vertical = prompt.as_ref().is_some_and(|p| p.vertical);
    let sub = prompt.as_ref().filter(|_| inside && !orbiting_cmd && !hand).and_then(|p| p.sub);
    let sub_hit = sub.zip(hover).and_then(|(k, at)| sub_hit(&scene, painted.occ.as_deref(), &pr, at, k));
    if let Some(h) = &sub_hit {
        h.paint(&painter, &pr);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let snapped = match hover {
        Some(at) if inside && wants_point && !orbiting_cmd && !vertical => snap_at(app, &scene, painted.occ.as_deref(), &pr, at),
        _ => None,
    };
    if let Some(s) = snapped {
        let q = pr.screen(s.p);
        let color = Color32::from_rgb(0xff, 0xc4, 0x00);
        super::snap3d::marker(&painter, q, s.kind, color);
        painter.text(
            q + egui::vec2(10.0, 10.0),
            egui::Align2::LEFT_TOP,
            crate::i18n::t(super::snap3d::label(s.kind)),
            egui::FontId::proportional(12.0),
            color,
        );
    }

    // The point under the crosshair, as the running command would take it (the plan view keeps
    // the same): a typed Dynamic Input entry such as `40,` or a typed distance is completed
    // from it, and the status bar shows it.
    let under = hover.filter(|_| inside && !orbiting_cmd && !hand);
    set_cursor(app, &scene, painted.occ.as_deref(), &pr, &v, under, snapped.map(|s| s.p));

    // ---- the running command's rubber band and preview, at the point under the cursor ----
    let mut height = None;
    if wants_point && inside && !orbiting_cmd && !hand {
        if vertical {
            height = hover.and_then(|at| height_gizmo(app, &painter, &pr, at));
        } else {
            // Dynamic UCS: the face under the cursor is the drawing plane until the first point.
            if let Some(at) = hover {
                app.session.ducs_aim(pr.plane(at));
            }
            paint_preview(app, ui, &painter, &scene, painted.occ.as_deref(), &pr, &v, hover, snapped.map(|s| s.p));
        }
    }

    // ---- window and crossing selection: drag from empty space ----
    window_select(app, ui, resp, &painter, &scene, painted.occ.as_deref(), &pr, &v, rect, mods.shift, picks);

    // ---- clicks ----
    if inside
        && resp.clicked()
        && !orbiting_cmd
        && !hand
        && !on_gizmo
        && let Some(at) = hover
    {
        match snapped {
            _ if sub == Some(SubObject::Edge) => match &sub_hit {
                Some(SubHit::Edge(_, _, q)) => {
                    if let Err(e) = give_point(app, *q) {
                        app.session.echo(e.to_string());
                    }
                }
                _ => app.session.echo("No solid edge there.".to_string()),
            },
            _ if vertical => {
                if let Some(h) = height
                    && let Err(e) = app.session.input(Input::Text(format!("{h}")))
                {
                    app.session.echo(e.to_string());
                }
            }
            // A point in space: its height goes with it, as a typed x,y,z does.
            Some(s) => {
                if let Err(e) = give_point(app, s.p) {
                    app.session.echo(e.to_string());
                }
            }
            None => click(app, &scene, painted.occ.as_deref(), &pr, &v, at),
        }
    }

    // ---- the right button: Enter while a command runs, the shortcut menu otherwise ----
    let right = ui.input(|i| i.pointer.secondary_clicked());
    if crate::context_menu::in_command(app, ui, inside, right) {
        let _ = app.session.input(Input::Enter);
    }
    if !app.session.prompting() {
        crate::context_menu::show(app, resp, false);
    }
    true
}

/// The point on the front-most face under screen point `at`: the line of sight meets the face's
/// plane there.
fn face_point(scene: &Scene, occ: Option<&Occluders>, pr: &Proj, at: Pos2) -> Option<Vec3> {
    let (_, i) = occ?.nearest(at)?;
    let t = scene.tris.get(i as usize)?;
    let (o, d) = pr.ray(at);
    let dn = d.dot(t.n);
    if dn.abs() < 1e-12 {
        return None;
    }
    let p = o + d * ((t.p[0] - o).dot(t.n) / dn);
    p.is_finite().then_some(p)
}

/// The 3D object snap under the cursor at `at`, if 3D snaps are on.
fn snap_at(app: &CadApp, scene: &Scene, occ: Option<&Occluders>, pr: &Proj, at: Pos2) -> Option<super::snap3d::Snap3> {
    let osmode3d = app.session.settings.osmode3d;
    let face_under = || face_point(scene, occ, pr, at);
    super::snap3d::pick(&scene.snaps, osmode3d, at, 10.0, |p| (pr.screen(p), pr.depth(p)), |q, z| occ.is_some_and(|o| o.hidden(q, z)), face_under)
}

/// What a repaint of the 3D view draws, kept until the drawing, the view, the canvas or the
/// selection changes: drawing the faces, binning them for hidden lines and cutting every edge
/// into visible pieces is done once, not on every frame.
#[derive(Clone, PartialEq)]
struct PaintKey {
    scene: (u64, u64),
    view: View3d,
    rect: Rect,
    /// Screen pixels per point: how fine the faces' picture is.
    density: f32,
    selection: u64,
    bg: Color32,
}

#[derive(Clone)]
struct Painted {
    key: PaintKey,
    shapes: Arc<Vec<Shape>>,
    occ: Option<Arc<Occluders>>,
    /// The faces' picture, which `shapes` draws: kept as long as they are.
    faces: Option<TextureHandle>,
    /// When the faces' picture was drawn with fewer pixels than the screen's because the view was
    /// moving (seconds, the context's clock): it is drawn again in full once the view has been still
    /// for [`SETTLE`].
    rough_since: Option<f64>,
}

/// The buffers the faces' picture of one canvas is drawn in, kept from one picture to the next while
/// the view moves: an orbit draws a picture every frame, and fresh buffers of a few million pixels
/// each time cost more than filling them. A still view lets them go.
#[derive(Clone, Default)]
struct PictureBuffers {
    /// The nearest depth at each pixel.
    depth: Vec<f64>,
    /// The last picture, shared with its texture until that has been sent to the graphics card;
    /// its pixels are drawn over for the next one once nothing else holds it.
    last: Option<Arc<ColorImage>>,
}

fn selection_key(selected: &std::collections::HashSet<Handle>) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hs: Vec<&Handle> = selected.iter().collect();
    hs.sort();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    hs.hash(&mut h);
    h.finish()
}

fn painted(
    ctx: &egui::Context,
    scene: &Scene,
    key: &PaintKey,
    pr: &Proj,
    selected: &std::collections::HashSet<Handle>,
    highlight: Color32,
) -> Painted {
    painted_in(ctx, egui::Id::unique("draftcraft-view3d-painted"), scene, key, pr, selected, highlight)
}

/// [`painted`], kept under `id`: one for the drawing area, one for each other 3D viewport.
fn painted_in(
    ctx: &egui::Context,
    id: egui::Id,
    scene: &Scene,
    key: &PaintKey,
    pr: &Proj,
    selected: &std::collections::HashSet<Handle>,
    highlight: Color32,
) -> Painted {
    let before = ctx.data(|d| d.get_temp::<Painted>(id));
    let now = ctx.input(|i| i.time);
    let max_side = ctx.input(|i| i.max_texture_side);
    if let Some(mut p) = before.clone().filter(|p| p.key == *key) {
        let Some(since) = p.rough_since else { return p };
        let wait = SETTLE - (now - since);
        if wait > 0.0 {
            ctx.request_repaint_after(std::time::Duration::try_from_secs_f64(wait.min(SETTLE)).unwrap_or_default());
            return p;
        }
        // The view has stopped: its faces again at the screen's own pixels, in the same texture.
        if let Some(t) = &mut p.faces {
            let picture = picture_in(ctx, id, scene, key, pr, picture_size(key.rect, key.density, max_side, MAX_PICTURE), false);
            t.set(picture, TextureOptions::NEAREST);
        }
        p.rough_since = None;
        ctx.data_mut(|d| d.insert_temp(id, p.clone()));
        return p;
    }
    let style = key.view.style;
    // Only the view has changed since the last paint: it is being orbited, panned or zoomed.
    let moving = before.as_ref().is_some_and(|p| PaintKey { view: key.view, ..p.key.clone() } == *key);
    let mut rough_since = None;
    let faces = (style.fills() && style != VisualStyle::XRay && !scene.tris.is_empty()).then(|| {
        let full = picture_size(key.rect, key.density, max_side, MAX_PICTURE);
        let size = if moving { picture_size(key.rect, key.density.min(1.0), max_side, MAX_MOVING_PICTURE) } else { full };
        let options = if size == full {
            TextureOptions::NEAREST
        } else {
            rough_since = Some(now);
            ctx.request_repaint_after(std::time::Duration::try_from_secs_f64(SETTLE).unwrap_or_default());
            TextureOptions::LINEAR
        };
        let picture = picture_in(ctx, id, scene, key, pr, size, moving);
        // An orbit makes a picture every frame: they take turns in one texture.
        match before.as_ref().and_then(|p| p.faces.clone()) {
            Some(mut t) => {
                t.set(picture, options);
                t
            }
            None => ctx.load_texture("draftcraft-view3d-faces", picture, options),
        }
    });
    if faces.is_none() {
        ctx.data_mut(|d| d.remove::<PictureBuffers>(id.with("faces")));
    }
    let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    let drawn = faces.as_ref().map(|t| Shape::image(t.id(), key.rect, whole, Color32::WHITE));
    let (shapes, occ) = paint(scene, &key.view, pr, key.rect, selected, highlight, key.bg, drawn);
    let p = Painted { key: key.clone(), shapes: Arc::new(shapes), occ: occ.map(Arc::new), faces, rough_since };
    ctx.data_mut(|d| d.insert_temp(id, p.clone()));
    p
}

/// [`faces_picture`] of `size` pixels for the canvas kept under `id`, drawn in its buffers; they are
/// kept for the next picture when the view is `moving`.
fn picture_in(ctx: &egui::Context, id: egui::Id, scene: &Scene, key: &PaintKey, pr: &Proj, size: [usize; 2], moving: bool) -> Arc<ColorImage> {
    let at = id.with("faces");
    let mut buffers = ctx.data_mut(|d| d.remove_temp::<PictureBuffers>(at)).unwrap_or_default();
    let picture = faces_picture(scene, &key.view, pr, key.rect, size, key.bg, &mut buffers);
    if moving {
        ctx.data_mut(|d| d.insert_temp(at, buffers));
    }
    picture
}

/// A 3D viewport other than the current one (VPORTS, tile `index`): the model in its view `v`,
/// with the selection, its UCS icon and its label; nothing in it takes input but the click that
/// makes it current.
pub(super) fn paint_tile(app: &CadApp, ui: &egui::Ui, rect: Rect, v: &View3d, index: usize) {
    let t = Tokens::get();
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, t.canvas);
    let pr = Proj::new(v, rect);
    grid::draw(app, ui.ctx(), egui::Id::unique("draftcraft-view3d-grid-tile").with(index), &painter, &pr, rect, v);
    let Some(scene) = scene(app, ui.ctx()) else { return };
    let selected: std::collections::HashSet<Handle> = app.session.state().map(|s| s.selection.iter().copied().collect()).unwrap_or_default();
    let highlight = Color32::from_rgb(0x4d, 0xa3, 0xff);
    let key = PaintKey { scene: scene.key, view: *v, rect, density: ui.ctx().pixels_per_point(), selection: selection_key(&selected), bg: t.canvas };
    let id = egui::Id::unique("draftcraft-view3d-tile").with(index);
    let painted = painted_in(ui.ctx(), id, &scene, &key, &pr, &selected, highlight);
    painter.extend(painted.shapes.iter().cloned());
    draw_axes(&painter, &pr, rect, t.text, &app.session.ucs());
    super::view3d_overlay::label(&painter, rect, v);
}

/// Most pixels of the faces' picture of a still view. It is drawn on the CPU: a canvas of 2560 by
/// 1440 pixels has 3.7 million; a larger one, or one on a screen of more pixels per point, gets
/// a picture a little coarser than the screen.
const MAX_PICTURE: usize = 4_000_000;
/// Most pixels of the faces' picture while the view moves (an orbit, a pan, a zoom), when one is
/// drawn every frame: at most one pixel per point too, so a screen of two pixels per point draws a
/// quarter of its pixels.
const MAX_MOVING_PICTURE: usize = 2_000_000;
/// How long the view stays still, in seconds, before a picture drawn while it moved is drawn
/// again in full.
const SETTLE: f64 = 0.2;

/// The size of the faces' picture of the canvas `rect`: the screen's own pixels, or fewer where the
/// graphics card (`max_side`) or `cap` pixels take no more.
fn picture_size(rect: Rect, density: f32, max_side: usize, cap: usize) -> [usize; 2] {
    let side = |points: f32| ((points * density).round().max(1.0) as usize).min(max_side.max(1));
    let (w, h) = (side(rect.width()), side(rect.height()));
    let pixels = w.saturating_mul(h);
    if pixels <= cap {
        return [w, h];
    }
    let k = (cap as f64 / pixels as f64).sqrt();
    [((w as f64 * k) as usize).max(1), ((h as f64 * k) as usize).max(1)]
}

/// `buf` made `n` copies of `value`, keeping its memory unless that holds far more.
fn refill<T: Copy>(buf: &mut Vec<T>, n: usize, value: T) {
    buf.clear();
    if buf.capacity() > n.saturating_mul(4) {
        buf.shrink_to(n);
    }
    buf.resize(n, value);
}

/// The faces of a shaded view as a picture: each pixel shows the face nearest the viewer there, and
/// is see-through where there is none.
///
/// Filling whole faces back to front, in the order of their middles, can't give that. A wide plate
/// and a bar just under it have no one order that is right all along: where the plate's middle is
/// farther away than the bar, the bar was painted over it and showed through the plate.
///
/// Drawn in `buffers`, which keep their memory for the next picture.
fn faces_picture(
    scene: &Scene,
    v: &View3d,
    pr: &Proj,
    rect: Rect,
    size: [usize; 2],
    canvas: Color32,
    buffers: &mut PictureBuffers,
) -> Arc<ColorImage> {
    let bg = rgb(canvas);
    let count = size[0].saturating_mul(size[1]);
    // The last picture's pixels once its texture has let go of them, else new ones.
    let mut pixels = buffers.last.take().and_then(|last| Arc::try_unwrap(last).ok()).map(|last| last.pixels).unwrap_or_default();
    refill(&mut pixels, count, Color32::TRANSPARENT);
    let nearest = &mut buffers.depth;
    refill(nearest, count, f64::INFINITY);
    // Where two faces lie in one plane the first stays, rather than a speckle of both.
    let same = pr.depth_eps(scene_size(scene) * 1e-9 + 1e-9);
    let (width, height) = (f64::from(rect.width()), f64::from(rect.height()));
    let (kx, ky) = (size[0] as f64 / width.max(1e-9), size[1] as f64 / height.max(1e-9));
    for tri in &scene.tris {
        if !pr.faces(tri.n, tri.p[0]) || !tri.p.iter().all(|p| pr.front(*p)) {
            continue;
        }
        let color = if v.style.shades() {
            let base = scene.solids.get(tri.solid as usize).map_or(Rgb(200, 200, 200), |s| display(s.color, s.aci7, bg));
            shade(v.style, base, tri.n, pr)
        } else {
            Color32::from_rgb(bg.0, bg.1, bg.2)
        };
        // In pixels from the picture's top left corner, with the depth.
        let corners = tri.p.map(|p| {
            let q = pr.offset(p);
            [(width / 2.0 + q.x) * kx, (height / 2.0 - q.y) * ky, pr.depth(p)]
        });
        each_pixel(&corners, size, |i, z| {
            if let (Some(near), Some(pixel)) = (nearest.get_mut(i), pixels.get_mut(i))
                && z < *near - same
            {
                *near = z;
                *pixel = color;
            }
        });
    }
    let picture = Arc::new(ColorImage::new(size, pixels));
    buffers.last = Some(picture.clone());
    picture
}

/// The pixels of a `w` by `h` picture whose centre lies in the triangle `t` (x, y and depth at each
/// corner), row by row, each with the triangle's depth there.
fn each_pixel(t: &[[f64; 3]; 3], [w, h]: [usize; 2], mut f: impl FnMut(usize, f64)) {
    let [a, b, c] = *t;
    let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    if t.iter().flatten().any(|v| !v.is_finite()) || !area.is_finite() || area.abs() < 1e-12 {
        return;
    }
    // The depth is a plane over the picture, kept within the corners' where the face is nearly edge on.
    let (near, far) = (a[2].min(b[2]).min(c[2]), a[2].max(b[2]).max(c[2]));
    let across = ((b[2] - a[2]) * (c[1] - a[1]) - (c[2] - a[2]) * (b[1] - a[1])) / area;
    let down = ((c[2] - a[2]) * (b[0] - a[0]) - (b[2] - a[2]) * (c[0] - a[0])) / area;
    let (top, bottom) = (a[1].min(b[1]).min(c[1]), a[1].max(b[1]).max(c[1]));
    // A hair of slack, so no pixel is left out between two faces that share an edge.
    let inside = |lo: f64, hi: f64, n: usize| {
        let (from, to) = ((lo - 0.5 - 1e-9).ceil().max(0.0), (hi - 0.5 + 1e-9).floor().min(n as f64 - 1.0));
        (from <= to).then_some(from as usize..=to as usize)
    };
    for y in inside(top, bottom, h).into_iter().flatten() {
        let cy = (y as f64 + 0.5).clamp(top, bottom);
        let (mut left, mut right) = (f64::INFINITY, f64::NEG_INFINITY);
        for (p, q) in [(a, b), (b, c), (c, a)] {
            if p[1] != q[1] && cy >= p[1].min(q[1]) && cy <= p[1].max(q[1]) {
                let x = p[0] + (cy - p[1]) / (q[1] - p[1]) * (q[0] - p[0]);
                (left, right) = (left.min(x), right.max(x));
            }
        }
        for x in inside(left, right, w).into_iter().flatten() {
            let z = a[2] + across * (x as f64 + 0.5 - a[0]) + down * (cy - a[1]);
            f(y * w + x, z.max(near).min(far));
        }
    }
}

/// Most extra pieces the faces are cut into for painting, over the whole view.
const MAX_PIECES: usize = 200_000;
/// A face triangle with an edge longer than this on screen (points) is cut in two for painting.
const PIECE: f32 = 48.0;

/// Triangle `t` cut across its longest edge, again and again, until no piece is longer on
/// screen than [`PIECE`] (or `budget` cuts are spent).
fn pieces(t: [Vec3; 3], pr: &Proj, budget: &mut usize, out: &mut Vec<[Vec3; 3]>) {
    let mut stack = vec![(t, 0u8)];
    while let Some((t, depth)) = stack.pop() {
        let [a, b, c] = t;
        let [sa, sb, sc] = t.map(|q| pr.screen(q));
        let (ab, bc, ca) = (sa.distance(sb), sb.distance(sc), sc.distance(sa));
        let longest = ab.max(bc).max(ca);
        if !longest.is_finite() || longest <= PIECE || depth >= 16 || *budget == 0 {
            out.push(t);
            continue;
        }
        *budget -= 1;
        // The longest edge first: (p, q) cut at its middle, r the corner across.
        let (p, q, r) = if ab >= bc && ab >= ca {
            (a, b, c)
        } else if bc >= ca {
            (b, c, a)
        } else {
            (c, a, b)
        };
        let m = (p + q) * 0.5;
        stack.push(([p, m, r], depth + 1));
        stack.push(([m, q, r], depth + 1));
    }
}

/// The shapes of the 3D view `v` of `scene`, with the `faces` of a shaded style as they were drawn
/// ([`faces_picture`]), and the faces binned for hidden lines and picking (styles with faces).
#[allow(clippy::too_many_arguments)]
fn paint(
    scene: &Scene,
    v: &View3d,
    pr: &Proj,
    rect: Rect,
    selected: &std::collections::HashSet<Handle>,
    highlight: Color32,
    canvas: Color32,
    faces: Option<Shape>,
) -> (Vec<Shape>, Option<Occluders>) {
    let bg = rgb(canvas);
    let mut out: Vec<Shape> = Vec::new();
    let size = scene_size(scene);
    let occ = v.style.fills().then(|| Occluders::new(scene, pr, rect, pr.depth_eps(size * 1e-6 + 1e-9)));

    // 2D fills lie on the XY plane under the solids: drawn first.
    let mut mesh = Mesh::default();
    for (p, c, aci7) in &scene.fills {
        let c = display(*c, *aci7, bg);
        add_tri(&mut mesh, p.map(|q| pr.screen(q)), Color32::from_rgb(c.0, c.1, c.2));
    }
    out.push(Shape::mesh(mesh));

    out.extend(faces);

    if v.style == VisualStyle::XRay {
        // See-through faces back to front, long ones in pieces so the order comes out right where
        // a long thin face (a beam's web) lies beside others.
        let mut budget = MAX_PIECES;
        let mut cut = Vec::new();
        let mut order: Vec<(f64, usize, [Vec3; 3])> = Vec::new();
        for (i, t) in scene.tris.iter().enumerate() {
            if !t.p.iter().all(|p| pr.front(*p)) {
                continue;
            }
            cut.clear();
            pieces(t.p, pr, &mut budget, &mut cut);
            for q in &cut {
                order.push((-(pr.depth(q[0]) + pr.depth(q[1]) + pr.depth(q[2])), i, *q));
            }
        }
        order.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut mesh = Mesh::default();
        for (_, i, q) in order {
            let Some(tri) = scene.tris.get(i) else { continue };
            let info = scene.solids.get(tri.solid as usize);
            let base = info.map_or(Rgb(200, 200, 200), |s| display(s.color, s.aci7, bg));
            add_tri(&mut mesh, q.map(|p| pr.screen(p)), shade(v.style, base, tri.n, pr));
            if mesh.vertices.len() > 60_000 {
                out.push(Shape::mesh(std::mem::take(&mut mesh)));
            }
        }
        out.push(Shape::mesh(mesh));
    }

    // Edges, 2D objects and silhouettes, the hidden parts left out.
    let mut shapes = Vec::new();
    let edge_color = |s: &Seg| -> Color32 {
        if selected.contains(&s.handle) {
            return highlight;
        }
        let c = display(s.color, s.aci7, bg);
        if s.solid.is_some() && v.style.shades() && v.style != VisualStyle::XRay {
            // Edges over lit faces: darker than the face.
            Color32::from_rgb(c.0 / 3, c.1 / 3, c.2 / 3)
        } else {
            Color32::from_rgb(c.0, c.1, c.2)
        }
    };
    for s in &scene.segs {
        if s.solid.is_some() && !v.style.edges() && !selected.contains(&s.handle) {
            continue;
        }
        visible_pieces(pr, occ.as_ref(), s.a, s.b, 0.0, Stroke::new(1.0, edge_color(s)), &mut shapes);
    }
    if v.style.fills() && v.style.edges() {
        for (a, b, t1, t2) in &scene.smooth {
            let (Some(x), Some(y)) = (scene.tris.get(*t1 as usize), scene.tris.get(*t2 as usize)) else { continue };
            if pr.faces(x.n, *a) == pr.faces(y.n, *a) {
                continue;
            }
            let Some(info) = scene.solids.get(x.solid as usize) else { continue };
            let seg = Seg { a: *a, b: *b, color: info.color, aci7: info.aci7, solid: Some(x.solid), handle: info.handle };
            // A silhouette runs along the rim of its own facets, which can stand a little in front
            // of it there: only what is more than a facet nearer hides it.
            visible_pieces(pr, occ.as_ref(), *a, *b, (*b - *a).len(), Stroke::new(1.0, edge_color(&seg)), &mut shapes);
        }
    } else if v.style == VisualStyle::Wireframe {
        // Wireframe: curved faces show their silhouettes too.
        for (a, b, t1, t2) in &scene.smooth {
            let (Some(x), Some(y)) = (scene.tris.get(*t1 as usize), scene.tris.get(*t2 as usize)) else { continue };
            if pr.faces(x.n, *a) != pr.faces(y.n, *a) {
                let info = scene.solids.get(x.solid as usize);
                let c = info.map_or(Rgb(255, 255, 255), |s| display(s.color, s.aci7, bg));
                let c = if info.is_some_and(|s| selected.contains(&s.handle)) { highlight } else { Color32::from_rgb(c.0, c.1, c.2) };
                shapes.push(Shape::line_segment([pr.screen(*a), pr.screen(*b)], Stroke::new(1.0, c)));
            }
        }
    }
    out.extend(shapes);
    (out, occ)
}

fn add_tri(mesh: &mut Mesh, p: [Pos2; 3], c: Color32) {
    if p.iter().any(|q| !(q.x.is_finite() && q.y.is_finite())) {
        return;
    }
    let Ok(base) = u32::try_from(mesh.vertices.len()) else { return };
    for q in p {
        mesh.colored_vertex(q, c);
    }
    mesh.add_triangle(base, base + 1, base + 2);
}

/// How big the scene is (for depth tolerances).
fn scene_size(scene: &Scene) -> f64 {
    let mut m = 0.0f64;
    for t in &scene.tris {
        for p in t.p {
            m = m.max(p.x.abs()).max(p.y.abs()).max(p.z.abs());
        }
    }
    if m.is_finite() && m > 0.0 { m } else { 1.0 }
}

/// Segment `a`–`b` in pieces about four points long, keeping those not behind a face (by more
/// than `slack`, in depth).
fn visible_pieces(pr: &Proj, occ: Option<&Occluders>, a: Vec3, b: Vec3, slack: f64, stroke: Stroke, out: &mut Vec<Shape>) {
    let Some((a, b)) = pr.clipped(a, b) else { return };
    let (sa, sb) = (pr.screen(a), pr.screen(b));
    if !(sa.x.is_finite() && sa.y.is_finite() && sb.x.is_finite() && sb.y.is_finite()) {
        return;
    }
    let Some(occ) = occ else {
        out.push(Shape::line_segment([sa, sb], stroke));
        return;
    };
    let len = sa.distance(sb);
    let n = ((len / 4.0).ceil() as usize).clamp(1, 64);
    let mut run: Option<Pos2> = None;
    let mut prev = sa;
    for k in 0..n {
        let t1 = (k + 1) as f64 / n as f64;
        let tm = (k as f64 + 0.5) / n as f64;
        let mid = a + (b - a) * tm;
        let end = if k + 1 == n { sb } else { pr.screen(a + (b - a) * t1) };
        // Its depth as if it stood `slack` nearer the viewer (`dir` looks into the scene).
        let seen = !occ.hidden(pr.screen(mid), pr.depth(mid - pr.dir * slack));
        match (seen, run) {
            (true, None) => run = Some(prev),
            (false, Some(start)) => {
                out.push(Shape::line_segment([start, prev], stroke));
                run = None;
            }
            _ => {}
        }
        prev = end;
    }
    if let Some(start) = run {
        out.push(Shape::line_segment([start, prev], stroke));
    }
}

/// Where the orbit turns: the middle of what the 3D view shows, kept by [`show`] for the
/// ViewCube too.
fn pivot_id() -> egui::Id {
    egui::Id::NULL.with("view3d_pivot")
}

/// `v` orbited by `azimuth` and `elevation` degrees about the middle of the model (or, with
/// nothing to look at, the point of the XY plane at the middle of the view).
pub(super) fn orbit(ctx: &egui::Context, v: &View3d, azimuth: f64, elevation: f64) -> Option<View3d> {
    let kept: Option<Vec3> = ctx.data(|d| d.get_temp(pivot_id()));
    match kept.or_else(|| v.on_xy(v.center).map(|p| p.to3(0.0))) {
        Some(p) => v.orbited_about(azimuth, elevation, p),
        None => v.orbited(azimuth, elevation),
    }
}

/// `v` turned freely by `yaw` and `pitch` degrees about the middle of the model.
fn free_orbit(ctx: &egui::Context, v: &View3d, yaw: f64, pitch: f64) -> Option<View3d> {
    let kept: Option<Vec3> = ctx.data(|d| d.get_temp(pivot_id()));
    match kept.or_else(|| v.on_xy(v.center).map(|p| p.to3(0.0))) {
        Some(p) => v.free_orbited_about(yaw, pitch, p),
        None => v.free_orbited(yaw, pitch),
    }
}

impl Scene {
    /// The middle of the scene's bounding box.
    fn middle(&self) -> Option<Vec3> {
        let mut b: Option<(Vec3, Vec3)> = None;
        for p in self.segs.iter().flat_map(|s| [s.a, s.b]).chain(self.tris.iter().flat_map(|t| t.p)) {
            if !p.is_finite() {
                continue;
            }
            b = Some(match b {
                None => (p, p),
                Some((lo, hi)) => (Vec3::new(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z)), Vec3::new(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z))),
            });
        }
        b.map(|(lo, hi)| (lo + hi) * 0.5)
    }
}

/// The running command's rubber band and preview at the point under the cursor `hover`: the
/// snap `snapped` if there is one, else the point on the face under it, else on the XY plane.
#[allow(clippy::too_many_arguments)]
fn paint_preview(
    app: &mut CadApp,
    ui: &egui::Ui,
    painter: &egui::Painter,
    scene: &Scene,
    occ: Option<&Occluders>,
    pr: &Proj,
    v: &View3d,
    hover: Option<Pos2>,
    snapped: Option<Vec3>,
) {
    let Some(at) = hover else { return };
    let p3 = snapped.or_else(|| face_point(scene, occ, pr, at)).or_else(|| world_point(app, pr, v, at));
    let Some(p) = p3 else { return };
    let (flat, z) = flat_point(app, p);
    app.session.point_z = Some(z);
    let ents = app.session.preview(flat);
    app.session.point_z = None;
    let t = Tokens::get();
    if let Ok(st) = app.session.state() {
        for (a, b) in preview_segments(&st.doc, &ents, pr.scale) {
            painter.line_segment([pr.screen(a), pr.screen(b)], Stroke::new(1.0, t.canvas_ink));
        }
    }
    painter.circle_stroke(pr.screen(p), 3.0, Stroke::new(1.0, t.accent));
    ui.ctx().request_repaint();
}

/// Window and crossing selection: a drag from empty space draws a rectangle (left to right a
/// window, right to left a crossing); its release selects, or answers a selection prompt.
#[allow(clippy::too_many_arguments)]
fn window_select(
    app: &mut CadApp,
    ui: &mut egui::Ui,
    resp: &egui::Response,
    painter: &egui::Painter,
    scene: &Scene,
    occ: Option<&Occluders>,
    pr: &Proj,
    v: &View3d,
    rect: Rect,
    shift: bool,
    picks: bool,
) {
    let t = Tokens::get();
    let win_id = ui.scope_id().with("win3d");
    let lasso_id = ui.scope_id().with("lasso3d");
    let mut win: Option<Pos2> = ui.data(|d| d.get_temp(win_id));
    let mut lasso: Option<Vec<Pos2>> = ui.data(|d| d.get_temp(lasso_id));
    if win.is_none()
        && lasso.is_none()
        && picks
        && resp.drag_started_by(egui::PointerButton::Primary)
        && let Some(o) = ui.input(|i| i.pointer.press_origin())
        && rect.contains(o)
        && !super::view3d_overlay::covers(app, rect, v, o)
        && pick(scene, occ, pr, o).is_none()
    {
        // Press and drag draws a lasso when PICKAUTO allows it, as in the plan view.
        if app.session.lasso_on() {
            lasso = Some(vec![o]);
        } else {
            win = Some(o);
            ui.data_mut(|d| d.insert_temp(win_id, o));
        }
    }
    if let Some(mut pts) = lasso {
        lasso_select(app, ui, resp, painter, scene, pr, &mut pts, shift);
        if resp.drag_stopped_by(egui::PointerButton::Primary) || !ui.input(|i| i.pointer.primary_down()) {
            ui.data_mut(|d| d.remove::<Vec<Pos2>>(lasso_id));
        } else {
            ui.data_mut(|d| d.insert_temp(lasso_id, pts));
        }
        return;
    }
    if let Some(o) = win {
        let end = ui.input(|i| i.pointer.interact_pos()).unwrap_or(o);
        let r = Rect::from_two_pos(o, end);
        let crossing = end.x < o.x;
        let stroke = if crossing { t.crossing_stroke } else { t.window_stroke };
        painter.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(stroke.r(), stroke.g(), stroke.b(), 40));
        painter.rect_stroke(r, 0.0, Stroke::new(1.0, stroke), egui::StrokeKind::Inside);
        if resp.drag_stopped_by(egui::PointerButton::Primary) {
            ui.data_mut(|d| d.remove::<Pos2>(win_id));
            take(app, handles_in(scene, pr, r, crossing), shift);
        }
        ui.ctx().request_repaint();
    }
}

/// Selected objects: to the prompt asking for them, else into the selection (Shift adds).
fn take(app: &mut CadApp, hits: Vec<Handle>, shift: bool) {
    let result = if app.session.current_prompt().is_some() {
        if hits.is_empty() { Ok(()) } else { app.session.input(Input::Pick(hits)) }
    } else {
        let mut sel = if shift { app.session.state().map(|s| s.selection.clone()).unwrap_or_default() } else { Vec::new() };
        for h in hits {
            if !sel.contains(&h) {
                sel.push(h);
            }
        }
        app.session.set_selection(sel);
        Ok(())
    };
    if let Err(e) = result {
        app.session.echo(e.to_string());
    }
}

/// Most points one 3D lasso keeps.
const MAX_LASSO: usize = 4096;

/// A lasso being dragged in the 3D view (`pts`, screen points from where the press began):
/// drawn as it goes; let go, it takes what it holds, a window when dragged rightwards first
/// and a crossing when leftwards, as the plan view's lasso does. A drag along a line rather
/// than round something is the rectangle from its first point to its last.
#[allow(clippy::too_many_arguments)]
fn lasso_select(
    app: &mut CadApp,
    ui: &egui::Ui,
    resp: &egui::Response,
    painter: &egui::Painter,
    scene: &Scene,
    pr: &Proj,
    pts: &mut Vec<Pos2>,
    shift: bool,
) {
    let t = Tokens::get();
    if let Some(p) = ui.input(|i| i.pointer.interact_pos())
        && pts.last().is_none_or(|q| q.distance(p) >= 2.0)
        && pts.len() < MAX_LASSO
    {
        pts.push(p);
    }
    let crossing = lasso_crossing(pts);
    let stroke = if crossing { t.crossing_stroke } else { t.window_stroke };
    if pts.len() >= 2 {
        let mut closed = pts.clone();
        if let Some(f) = pts.first() {
            closed.push(*f);
        }
        painter.add(egui::Shape::line(closed, Stroke::new(1.5, stroke)));
    }
    if resp.drag_stopped_by(egui::PointerButton::Primary) {
        let hits = match thin_lasso(pts) {
            Some(r) => handles_in(scene, pr, r, crossing),
            None => handles_in_lasso(scene, pr, pts, crossing),
        };
        take(app, hits, shift);
    }
    ui.ctx().request_repaint();
}

/// Whether a lasso selects as a crossing: its first move past a few points went leftwards.
fn lasso_crossing(pts: &[Pos2]) -> bool {
    let Some(&start) = pts.first() else { return false };
    pts.iter().find(|q| q.distance(start) > 4.0).is_some_and(|q| q.x < start.x)
}

/// A lasso that encloses little of the box round it and ends well away from its start (a drag
/// along a line): the rectangle from its first point to its last.
fn thin_lasso(pts: &[Pos2]) -> Option<Rect> {
    let (&a, &b) = (pts.first()?, pts.last()?);
    let bound = Rect::from_points(pts);
    let boxed = bound.width() * bound.height();
    let twice: f32 = pts.iter().zip(pts.iter().cycle().skip(1)).map(|(p, q)| p.x * q.y - q.x * p.y).sum();
    let thin = boxed.is_nan() || boxed <= 0.0 || (twice / 2.0).abs() < boxed * 0.1;
    let open = a.distance(b) >= bound.min.distance(bound.max) * 0.5;
    (thin && open || pts.len() < 3).then(|| Rect::from_two_pos(a, b))
}

/// Whether screen point `p` is inside the closed polygon `poly` (even-odd).
fn in_polygon(p: Pos2, poly: &[Pos2]) -> bool {
    let mut inside = false;
    for (a, b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
        if (a.y > p.y) != (b.y > p.y) {
            let x = a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x);
            if p.x < x {
                inside = !inside;
            }
        }
    }
    inside
}

/// Whether segments `a`–`b` and `c`–`d` cross.
fn segments_cross(a: Pos2, b: Pos2, c: Pos2, d: Pos2) -> bool {
    let side = |p: Pos2, q: Pos2, r: Pos2| (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x);
    let (d1, d2, d3, d4) = (side(c, d, a), side(c, d, b), side(a, b, c), side(a, b, d));
    (d1 > 0.0) != (d2 > 0.0) && (d3 > 0.0) != (d4 > 0.0)
}

/// The objects a lasso (`poly`, screen points, closed) takes: a window lasso those drawn
/// entirely inside it, a crossing lasso those it touches. Hidden parts count, as for the
/// rectangle.
fn handles_in_lasso(scene: &Scene, pr: &Proj, poly: &[Pos2], crossing: bool) -> Vec<Handle> {
    if poly.len() < 3 {
        return Vec::new();
    }
    let bound = Rect::from_points(poly);
    let mut seen: HashMap<Handle, (bool, bool)> = HashMap::new();
    for s in &scene.segs {
        let (a, b) = (pr.screen(s.a), pr.screen(s.b));
        if !(a.x.is_finite() && a.y.is_finite() && b.x.is_finite() && b.y.is_finite()) {
            continue;
        }
        let e = seen.entry(s.handle).or_insert((true, false));
        if !seg_hits_rect(a, b, bound) {
            e.0 = false;
            continue;
        }
        let crosses = poly.iter().zip(poly.iter().cycle().skip(1)).any(|(c, d)| segments_cross(a, b, *c, *d));
        let (ia, ib) = (in_polygon(a, poly), in_polygon(b, poly));
        e.0 &= ia && ib && !crosses;
        e.1 |= ia || ib || crosses;
    }
    let mut out: Vec<Handle> = seen.into_iter().filter(|(_, (all, any))| if crossing { *any } else { *all }).map(|(h, _)| h).collect();
    out.sort();
    out
}

/// The line segments of a command's preview objects (its rubber band, copies of the objects it
/// moves), in drawing coordinates: objects in space by their own edges, the others from their plan
/// drawing at their height.
fn preview_segments(doc: &Drawing, ents: &[draftcraft_doc::Entity], scale: f64) -> Vec<(Vec3, Vec3)> {
    let mut out: Vec<(Vec3, Vec3)> = Vec::new();
    for e in ents {
        if out.len() >= MAX_SEGMENTS {
            break;
        }
        let z = match draftcraft_render::wire3d::placement(e) {
            Placement::Spatial(w) => {
                for line in &w.lines {
                    out.extend(line.windows(2).filter_map(|p| Some((*p.first()?, *p.get(1)?))));
                }
                continue;
            }
            Placement::Lifted(z) => z,
            Placement::Flat => 0.0,
        };
        let list = super::rebuilt_preview(doc, std::iter::once(e), scale);
        for p in &list.prims {
            if p.kind != Kind::Polyline {
                continue;
            }
            let start = usize::try_from(p.start).unwrap_or(usize::MAX);
            let end = start.saturating_add(usize::try_from(p.len).unwrap_or(0));
            if let Some(pts) = list.verts.get(start..end) {
                out.extend(pts.windows(2).filter_map(|w| Some((w.first()?.to3(z), w.get(1)?.to3(z)))));
            }
        }
    }
    out
}

/// Where the UCS's X, Y and Z axes point on the screen, 24 points long.
fn axis_dirs(pr: &Proj, ucs: &draftcraft_engine::ucs::UcsFrame) -> [(egui::Vec2, &'static str); 3] {
    [(ucs.x, "X"), (ucs.y, "Y"), (ucs.z(), "Z")].map(|(a, n)| (egui::vec2(a.dot(pr.x) as f32, -(a.dot(pr.y) as f32)) * 24.0, n))
}

/// The current UCS's X, Y and Z axes in the lower left corner (the world's while the UCS is the
/// World UCS). A "W" marks the World UCS, as in the plan view's icon.
fn draw_axes(p: &egui::Painter, pr: &Proj, rect: Rect, text: Color32, ucs: &draftcraft_engine::ucs::UcsFrame) {
    let o = rect.left_bottom() + egui::vec2(36.0, -36.0);
    if ucs.is_world() {
        p.text(o + egui::vec2(-14.0, 14.0), egui::Align2::CENTER_CENTER, "W", egui::FontId::proportional(9.0), text);
    }
    let dirs = axis_dirs(pr, ucs);
    for ((d, name), col) in
        dirs.into_iter().zip([Color32::from_rgb(0xe0, 0x50, 0x50), Color32::from_rgb(0x50, 0xc0, 0x60), Color32::from_rgb(0x50, 0x80, 0xe0)])
    {
        p.line_segment([o, o + d], Stroke::new(2.0, col));
        p.text(o + d * 1.25, egui::Align2::CENTER_CENTER, name, egui::FontId::proportional(10.0), text);
    }
}

/// The edge or face of a solid under the cursor at a prompt that picks one.
enum SubHit {
    /// An edge: its ends, and the point on it nearest the cursor.
    Edge(Vec3, Vec3, Vec3),
    /// A face: the edges of the solid that lie in its plane.
    Face(Vec<(Vec3, Vec3)>),
}

impl SubHit {
    fn paint(&self, p: &egui::Painter, pr: &Proj) {
        let hot = Stroke::new(2.5, Color32::from_rgb(0xff, 0xc8, 0x50));
        match self {
            SubHit::Edge(a, b, _) => {
                p.line_segment([pr.screen(*a), pr.screen(*b)], hot);
            }
            SubHit::Face(edges) => {
                for (a, b) in edges {
                    p.line_segment([pr.screen(*a), pr.screen(*b)], hot);
                }
            }
        }
    }
}

/// Pixels within which an edge is under the cursor.
const EDGE_REACH: f32 = 8.0;

fn sub_hit(scene: &Scene, occ: Option<&Occluders>, pr: &Proj, at: Pos2, kind: SubObject) -> Option<SubHit> {
    match kind {
        SubObject::Edge => {
            let mut best: Option<(f32, &Seg, f64)> = None;
            for s in scene.segs.iter().filter(|s| s.solid.is_some()) {
                let (a, b) = (pr.screen(s.a), pr.screen(s.b));
                let d = dist_to_segment(at, a, b);
                if d > EDGE_REACH || best.is_some_and(|(bd, ..)| bd <= d) {
                    continue;
                }
                let ab = b - a;
                let len2 = ab.x * ab.x + ab.y * ab.y;
                let t = if len2 > 0.0 { (((at - a).x * ab.x + (at - a).y * ab.y) / len2).clamp(0.0, 1.0) } else { 0.0 };
                let q = s.a + (s.b - s.a) * f64::from(t);
                // An edge behind a face is not under the cursor.
                if occ.is_some_and(|o| o.hidden(pr.screen(q), pr.depth(q))) {
                    continue;
                }
                best = Some((d, s, f64::from(t)));
            }
            best.map(|(_, s, t)| SubHit::Edge(s.a, s.b, s.a + (s.b - s.a) * t))
        }
        SubObject::Face => {
            let i = match occ {
                Some(o) => o.nearest(at).map(|(_, i)| i as usize)?,
                None => {
                    let mut best: Option<(f64, usize)> = None;
                    for (i, t) in scene.tris.iter().enumerate() {
                        if let Some(z) = depth_in(&t.p.map(|p| pr.screen(p)), &t.p.map(|p| pr.depth(p)), at)
                            && best.is_none_or(|(b, _)| z < b)
                        {
                            best = Some((z, i));
                        }
                    }
                    best?.1
                }
            };
            let t = scene.tris.get(i)?;
            let eps = 1e-6 * (1.0 + t.p[0].len());
            let edges: Vec<(Vec3, Vec3)> = scene
                .segs
                .iter()
                .filter(|s| s.solid == Some(t.solid) && (s.a - t.p[0]).dot(t.n).abs() < eps && (s.b - t.p[0]).dot(t.n).abs() < eps)
                .map(|s| (s.a, s.b))
                .collect();
            Some(SubHit::Face(edges))
        }
    }
}

/// The height on the vertical line through `base` nearest the line of sight through `at`.
fn vertical_z(pr: &Proj, at: Pos2, base: Vec2) -> Option<f64> {
    let (o, d) = pr.ray(at);
    let o = o - base.to3(0.0);
    let denom = 1.0 - d.z * d.z;
    (denom >= 1e-6).then(|| (o.z - d.z * d.dot(o)) / denom).filter(|z| z.is_finite())
}

/// The height the cursor means at a height prompt: the point of the vertical line through the
/// prompt's base nearest the line of sight, above the last point. Draws the vertical, and the
/// footprint (the preview) at the base and at that height.
fn height_gizmo(app: &mut CadApp, painter: &egui::Painter, pr: &Proj, at: Pos2) -> Option<f64> {
    let base = app.session.current_prompt()?.base.unwrap_or(app.session.last_point);
    let z0 = app.session.last_z;
    let z = vertical_z(pr, at, base)?;
    let h = z - z0;
    if !h.is_finite() {
        return None;
    }
    let t = Tokens::get();
    let hi = base.to3(z);
    painter.line_segment([pr.screen(base.to3(z0)), pr.screen(hi)], Stroke::new(1.0, t.accent));
    let ents = app.session.preview(base + Vec2::new(1e-6, 0.0));
    if let Ok(st) = app.session.state() {
        for (a, b) in preview_segments(&st.doc, &ents, pr.scale) {
            for dz in [z0, z] {
                let up = Vec3::new(0.0, 0.0, dz - a.z.min(b.z));
                painter.line_segment([pr.screen(a + up), pr.screen(b + up)], Stroke::new(1.0, t.canvas_ink));
            }
        }
    }
    painter.text(pr.screen(hi) + egui::vec2(8.0, -8.0), egui::Align2::LEFT_BOTTOM, format!("{h:.4}"), egui::FontId::proportional(12.0), t.accent);
    Some(h)
}

/// The point of the drawing plane under screen point `at`: the XY plane, or the UCS plane while a
/// command draws in a tilted UCS.
fn world_point(app: &CadApp, pr: &Proj, v: &View3d, at: Pos2) -> Option<Vec3> {
    match app.session.ucs_run_frame() {
        Some(f) => v.on_plane(pr.plane(at), f.origin, f.z()),
        None => v.on_xy(pr.plane(at)).map(|q| q.to3(0.0)),
    }
}

/// Keep the drawing area's cursor at the point under screen point `at` (the object snap `snapped`,
/// a solid's face, or the drawing plane), as the running command takes it; none while `at` is
/// `None` (off the view, orbiting or panning).
fn set_cursor(app: &mut CadApp, scene: &Scene, occ: Option<&Occluders>, pr: &Proj, v: &View3d, at: Option<Pos2>, snapped: Option<Vec3>) {
    let under = at
        .and_then(|at| snapped.or_else(|| face_point(scene, occ, pr, at)).or_else(|| world_point(app, pr, v, at)))
        .map(|p| flat_point(app, p).0)
        .filter(|p| p.is_finite());
    app.canvas.cursor = under;
    if let Some(p) = under {
        app.session.cursor = p;
    }
}

/// A world point as the running command takes it: as it is, or in the UCS's own coordinates
/// while the command draws in a tilted UCS. The plan point and its height.
fn flat_point(app: &CadApp, p: Vec3) -> (Vec2, f64) {
    match app.session.ucs_run_frame() {
        Some(f) => {
            let q = f.to_ucs3(p);
            (q.xy(), q.z)
        }
        None => (p.xy(), p.z),
    }
}

/// Give the running command the world point `p`, with its height.
fn give_point(app: &mut CadApp, p: Vec3) -> draftcraft_engine::Result<()> {
    let (flat, z) = flat_point(app, p);
    app.session.point_z = Some(z);
    let r = app.session.input(Input::Point(flat));
    app.session.point_z = None;
    r
}

/// A click at screen point `at`: a pick for a selection prompt or the selection, a point on the
/// XY plane for a point prompt.
fn click(app: &mut CadApp, scene: &Scene, occ: Option<&Occluders>, pr: &Proj, v: &View3d, at: Pos2) {
    let hit = pick(scene, occ, pr, at);
    let prompt = app.session.current_prompt();
    let result = match prompt {
        Some(p) if p.accept.select => match hit {
            Some(h) => app.session.input(Input::Pick(vec![h])),
            None => Ok(()),
        },
        // A point on a solid's face is taken on the face, with its height; elsewhere it is on
        // the XY plane.
        Some(p)
            if p.accept.point
                && !p.accept.select
                && let Some(q) = face_point(scene, occ, pr, at) =>
        {
            give_point(app, q)
        }
        Some(p) if p.accept.point => match world_point(app, pr, v, at) {
            Some(w) => give_point(app, w),
            None => {
                app.session.echo("This view looks along the XY plane: type the point, or pick it in a view from above (VPOINT, PLAN)".to_string());
                Ok(())
            }
        },
        Some(_) => Ok(()),
        None => {
            match hit {
                Some(h) => {
                    let mut sel = app.session.state().map(|s| s.selection.clone()).unwrap_or_default();
                    if let Some(i) = sel.iter().position(|x| *x == h) {
                        sel.remove(i);
                    } else {
                        sel.push(h);
                    }
                    app.session.set_selection(sel);
                }
                None => app.session.set_selection(Vec::new()),
            }
            Ok(())
        }
    };
    if let Err(e) = result {
        app.session.echo(e.to_string());
    }
}

/// The object under screen point `at`: the front-most solid face, else the nearest 2D object or
/// solid edge within a few points.
fn pick(scene: &Scene, occ: Option<&Occluders>, pr: &Proj, at: Pos2) -> Option<Handle> {
    let face = match occ {
        Some(o) => o.nearest(at).and_then(|(_, i)| scene.tris.get(i as usize)).map(|t| t.solid),
        None => {
            // Wireframe: any face under the cursor, nearest first.
            let mut best: Option<(f64, u32)> = None;
            for t in &scene.tris {
                let s = t.p.map(|p| pr.screen(p));
                let d = t.p.map(|p| pr.depth(p));
                if let Some(z) = depth_in(&s, &d, at)
                    && best.is_none_or(|(b, _)| z < b)
                {
                    best = Some((z, t.solid));
                }
            }
            best.map(|(_, s)| s)
        }
    };
    if let Some(s) = face.and_then(|i| scene.solids.get(i as usize)) {
        return Some(s.handle);
    }
    let mut best: Option<(f32, Handle)> = None;
    for s in &scene.segs {
        let d = dist_to_segment(at, pr.screen(s.a), pr.screen(s.b));
        if d <= 5.0 && best.is_none_or(|(b, _)| d < b) {
            best = Some((d, s.handle));
        }
    }
    best.map(|(_, h)| h)
}

/// Whether segment `a`–`b` touches `r` (Liang–Barsky clip).
fn seg_hits_rect(a: Pos2, b: Pos2, r: Rect) -> bool {
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    let d = b - a;
    for (p, q) in [(-d.x, a.x - r.left()), (d.x, r.right() - a.x), (-d.y, a.y - r.top()), (d.y, r.bottom() - a.y)] {
        if p == 0.0 {
            if q < 0.0 {
                return false;
            }
        } else {
            let t = q / p;
            if p < 0.0 {
                t0 = t0.max(t);
            } else {
                t1 = t1.min(t);
            }
            if t0 > t1 {
                return false;
            }
        }
    }
    true
}

/// The objects a selection rectangle `r` (screen points) takes: a window takes those drawn
/// entirely inside it, a crossing window those it touches. Parts hidden behind faces count
/// (as in AutoCAD, selection ignores hidden lines).
fn handles_in(scene: &Scene, pr: &Proj, r: Rect, crossing: bool) -> Vec<Handle> {
    // Per object: all of its segments inside, any of them touched.
    let mut seen: HashMap<Handle, (bool, bool)> = HashMap::new();
    for s in &scene.segs {
        let (a, b) = (pr.screen(s.a), pr.screen(s.b));
        if !(a.x.is_finite() && a.y.is_finite() && b.x.is_finite() && b.y.is_finite()) {
            continue;
        }
        let e = seen.entry(s.handle).or_insert((true, false));
        e.0 &= r.contains(a) && r.contains(b);
        e.1 |= seg_hits_rect(a, b, r);
    }
    let mut out: Vec<Handle> = seen.into_iter().filter(|(_, (all, any))| if crossing { *any } else { *all }).map(|(h, _)| h).collect();
    out.sort();
    out
}

fn dist_to_segment(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let l2 = ab.length_sq();
    if l2.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / l2).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A height dimensioned on a wall that faces -X: the end of its line is at (-20, 72) in the
    /// dimension's picture and at (10, 20, 72) in the drawing.
    #[test]
    fn a_dimension_on_a_wall_stands_on_the_wall() {
        let normal = Vec3::new(-1.0, 0.0, 0.0);
        let defpt = Vec3::new(10.0, 20.0, 72.0);
        let at = on_plane(normal, defpt.dot(normal)).apply(Vec3::new(-20.0, 72.0, 0.0));
        assert!((at - defpt).len() < 1e-9, "{at:?}");
    }

    /// A block on a wall that faces +X: AutoCAD keeps (80, 40, 10) in the wall's own
    /// coordinates, and shows it at (10, 80, 40) with its front to +X and its top up.
    #[test]
    fn a_block_on_a_wall_stands_on_the_wall() {
        let kind: EntityKind = serde_json::from_value(serde_json::json!({
            "type": "insert", "block": "BOX", "insert": {"x": 80.0, "y": 40.0, "z": 10.0}, "scale": {"x": 1.0, "y": 1.0, "z": 1.0},
            "rotation": 0.0, "attribs": [], "cols": 1, "rows": 1, "colSpacing": 0.0, "rowSpacing": 0.0
        }))
        .unwrap();
        let EntityKind::Insert(ins) = kind else { panic!("an insert") };
        let x = Vec3::new(1.0, 0.0, 0.0);
        let at = |n: Vec3, p: Vec3| insert_matrix(&ins, n, Vec3::ZERO, 0, 0).apply(p);
        let near = |a: Vec3, b: Vec3| (a - b).len() < 1e-9;
        assert!(near(at(x, Vec3::ZERO), Vec3::new(10.0, 80.0, 40.0)));
        assert!(near(at(x, Vec3::Z) - at(x, Vec3::ZERO), x), "its front faces out of the wall");
        assert!(near(at(x, Vec3::new(0.0, 1.0, 0.0)) - at(x, Vec3::ZERO), Vec3::Z), "its top is up");
        // On the floor nothing changes, and a normal that is no direction is the floor.
        for level in [Vec3::Z, Vec3::ZERO, Vec3::new(f64::NAN, 0.0, 1.0)] {
            assert!(near(at(level, Vec3::ZERO), Vec3::new(80.0, 40.0, 10.0)));
        }
    }

    /// A mirrored block reference as the readers leave it: a normal a hair off -Z, (1e-5, 0, -1),
    /// already turned into what it draws (the mirrored point, a negative X scale). The 3D view
    /// mirrored it a second time (X and Z flipped) while the plan view had it right: its solid,
    /// its edges and the plan stood up all go where the plan draws it.
    #[test]
    fn a_mirrored_reference_just_off_upside_down_is_where_the_plan_has_it() {
        let mut s = draftcraft_engine::Session::new();
        let cube = s.execute("box", &serde_json::json!({"corner1": [0, 0], "corner2": [10, 10], "height": 10})).unwrap();
        let post = s.execute("line", &serde_json::json!({"points": [[0, 0, 0], [0, 0, 5]]})).unwrap();
        s.execute(
            "block",
            &serde_json::json!({"name": "CUBE", "base": [0, 0], "handles": [cube["handle"].clone(), post["handles"][0].clone()], "keep": "delete"}),
        )
        .unwrap();
        let r = s.execute("insert", &serde_json::json!({"name": "CUBE", "at": [100, 0]})).unwrap();
        let h = Handle::parse_hex(r["handle"].as_str().unwrap()).unwrap();
        s.doc_mut()
            .unwrap()
            .modify_entity(h, |e| {
                e.common.extrusion = Vec3::new(1e-5, 0.0, -1.0);
                if let EntityKind::Insert(ins) = &mut e.kind {
                    ins.scale.x = -1.0;
                }
            })
            .unwrap();
        let st = s.state().unwrap();
        let e = st.doc.space(&Space::Model).unwrap().get(h).unwrap();
        assert!(!tilted(e.common.extrusion));
        assert!(stood_up(&st.doc, e).is_none(), "its plan is not stood up on a plane of its own");
        // The plan view draws it over x 90..100 and y 0..10.
        let plan = draftcraft_doc::extent_bounds(&st.doc, e);
        assert!((plan.min - Vec2::new(90.0, 0.0)).len() < 1e-6 && (plan.max - Vec2::new(100.0, 10.0)).len() < 1e-6, "{plan:?}");
        let scene = Scene::build(&st.doc, (st.uid, st.revision));
        assert_eq!(scene.solids.len(), 1);
        let ours: Vec<Vec3> =
            scene.tris.iter().flat_map(|t| t.p).chain(scene.segs.iter().filter(|g| g.handle == h).flat_map(|g| [g.a, g.b])).collect();
        assert!(!scene.tris.is_empty() && ours.len() > scene.tris.len() * 3);
        let inside = |p: &Vec3| {
            (plan.min.x - 1e-6..=plan.max.x + 1e-6).contains(&p.x)
                && (plan.min.y - 1e-6..=plan.max.y + 1e-6).contains(&p.y)
                && (-1e-6..=10.0 + 1e-6).contains(&p.z)
        };
        assert!(ours.iter().all(inside), "{:?}", ours.iter().find(|p| !inside(p)));
        assert!(scene.tris.iter().flat_map(|t| t.p).any(|p| (p.z - 10.0).abs() < 1e-6), "its top is up");
        // The post at the block's base point stands up from (100, 0).
        let post = |g: &&Seg| g.handle == h && g.solid.is_none();
        assert!(
            scene
                .segs
                .iter()
                .filter(post)
                .any(|g| (g.a - Vec3::new(100.0, 0.0, 0.0)).len() < 1e-6 && (g.b - Vec3::new(100.0, 0.0, 5.0)).len() < 1e-6),
            "{:?}",
            scene.segs.iter().filter(post).map(|g| (g.a, g.b)).collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_point_inside_a_screen_triangle_gets_its_depth() {
        let s = [pos2(0.0, 0.0), pos2(10.0, 0.0), pos2(0.0, 10.0)];
        let d = [1.0, 2.0, 3.0];
        let z = depth_in(&s, &d, pos2(0.0, 0.0)).unwrap();
        assert!((z - 1.0).abs() < 1e-6);
        assert!(depth_in(&s, &d, pos2(9.0, 9.0)).is_none());
        let flat = [pos2(0.0, 0.0), pos2(1.0, 1.0), pos2(2.0, 2.0)];
        assert!(depth_in(&flat, &d, pos2(1.0, 1.0)).is_none());
    }

    #[test]
    fn colour_7_follows_the_background() {
        assert_eq!(display(Rgb(1, 2, 3), true, Rgb(0, 0, 0)), Rgb(255, 255, 255));
        assert_eq!(display(Rgb(1, 2, 3), true, Rgb(255, 255, 255)), Rgb(0, 0, 0));
        assert_eq!(display(Rgb(1, 2, 3), false, Rgb(0, 0, 0)), Rgb(1, 2, 3));
    }

    #[test]
    fn a_box_hides_its_back_edges_in_the_hidden_style() {
        let mut s = draftcraft_engine::Session::new();
        s.execute("box", &serde_json::json!({"corner1": [0, 0], "corner2": [10, 10], "height": 10})).unwrap();
        let st = s.state().unwrap();
        let scene = Scene::build(&st.doc, (st.uid, st.revision));
        assert!(!scene.tris.is_empty() && !scene.segs.is_empty());
        let v = View3d::new(Vec3::new(-1.0, 1.0, -1.0), Vec2::new(0.0, 5.0), 40.0, VisualStyle::Hidden).unwrap();
        let rect = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
        let v = v.fitted(&st.doc, 800.0 / 600.0);
        let pr = Proj::new(&v, rect);
        let occ = Occluders::new(&scene, &pr, rect, 1e-5);
        // The corner farthest from a south-east viewer above is (0, 10, 0): hidden. The nearest,
        // (10, 0, 10), is seen.
        let far = Vec3::new(0.0, 10.0, 0.0);
        let near = Vec3::new(10.0, 0.0, 10.0);
        assert!(occ.hidden(pr.screen(far), pr.depth(far)));
        assert!(!occ.hidden(pr.screen(near), pr.depth(near)));
        // Clicking the box's middle picks it.
        let mid = pr.screen(Vec3::new(5.0, 5.0, 5.0));
        assert!(pick(&scene, Some(&occ), &pr, mid).is_some());
        assert!(pick(&scene, Some(&occ), &pr, pos2(1.0, 1.0)).is_none());
    }

    #[test]
    fn a_window_takes_what_is_inside_and_a_crossing_what_it_touches() {
        let mut s = draftcraft_engine::Session::new();
        s.execute("box", &serde_json::json!({"corner1": [0, 0], "corner2": [10, 10], "height": 10})).unwrap();
        s.execute("box", &serde_json::json!({"corner1": [100, 0], "corner2": [110, 10], "height": 10})).unwrap();
        let st = s.state().unwrap();
        let scene = Scene::build(&st.doc, (st.uid, st.revision));
        let rect = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
        let v = View3d::new(Vec3::new(-1.0, 1.0, -1.0), Vec2::new(0.0, 5.0), 40.0, VisualStyle::Hidden).unwrap().fitted(&st.doc, 800.0 / 600.0);
        let pr = Proj::new(&v, rect);
        let first = pr.screen(Vec3::new(5.0, 5.0, 5.0));
        // A small rectangle on the first box's middle touches it but does not contain it.
        let small = Rect::from_center_size(first, egui::vec2(6.0, 6.0));
        assert_eq!(handles_in(&scene, &pr, small, true).len(), 1);
        assert!(handles_in(&scene, &pr, small, false).is_empty());
        // The whole view holds both boxes in a window.
        assert_eq!(handles_in(&scene, &pr, rect, false).len(), 2);
        // A rectangle away from both takes nothing.
        let away = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(3.0, 3.0));
        assert!(handles_in(&scene, &pr, away, true).is_empty());
    }

    #[test]
    /// The 3D lasso: a loop round the first box takes it, a window lasso through it takes
    /// nothing, a crossing one through it takes it; a straight drag is a rectangle.
    fn a_lasso_takes_what_it_goes_round() {
        let mut s = draftcraft_engine::Session::new();
        s.execute("box", &serde_json::json!({"corner1": [0, 0], "corner2": [10, 10], "height": 10})).unwrap();
        s.execute("box", &serde_json::json!({"corner1": [100, 0], "corner2": [110, 10], "height": 10})).unwrap();
        let st = s.state().unwrap();
        let scene = Scene::build(&st.doc, (st.uid, st.revision));
        let rect = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
        let v = View3d::new(Vec3::new(-1.0, 1.0, -1.0), Vec2::new(0.0, 5.0), 40.0, VisualStyle::Hidden).unwrap().fitted(&st.doc, 800.0 / 600.0);
        let pr = Proj::new(&v, rect);
        let mid = pr.screen(Vec3::new(5.0, 5.0, 5.0));
        // A loop of 24 points round the first box, wide enough to hold it.
        let r = (0..8)
            .map(|k| {
                pr.screen(Vec3::new(if k & 1 == 0 { 0.0 } else { 10.0 }, if k & 2 == 0 { 0.0 } else { 10.0 }, if k & 4 == 0 { 0.0 } else { 10.0 }))
                    .distance(mid)
            })
            .fold(0.0f32, f32::max)
            + 10.0;
        let ring: Vec<Pos2> = (0..24)
            .map(|k| {
                let a = k as f32 / 24.0 * std::f32::consts::TAU;
                mid + egui::vec2(a.cos(), a.sin()) * r
            })
            .collect();
        assert_eq!(handles_in_lasso(&scene, &pr, &ring, false).len(), 1);
        // A small loop in its middle: inside nothing, touching it.
        let small: Vec<Pos2> = ring.iter().map(|p| mid + (*p - mid) * (6.0 / r)).collect();
        assert!(handles_in_lasso(&scene, &pr, &small, false).is_empty());
        assert_eq!(handles_in_lasso(&scene, &pr, &small, true).len(), 1);
        // Leftwards first is a crossing; a straight drag is the rectangle it spans.
        assert!(lasso_crossing(&[pos2(100.0, 100.0), pos2(90.0, 101.0)]) && !lasso_crossing(&[pos2(100.0, 100.0), pos2(110.0, 99.0)]));
        let line = [pos2(10.0, 10.0), pos2(50.0, 30.0), pos2(100.0, 50.0)];
        assert_eq!(thin_lasso(&line), Some(Rect::from_two_pos(pos2(10.0, 10.0), pos2(100.0, 50.0))));
        assert!(thin_lasso(&ring).is_none());
        assert!(in_polygon(mid, &ring) && !in_polygon(pos2(0.0, 0.0), &ring));
    }

    #[test]
    fn a_segment_crossing_a_rectangle_touches_it() {
        let r = Rect::from_min_max(pos2(10.0, 10.0), pos2(20.0, 20.0));
        assert!(seg_hits_rect(pos2(0.0, 15.0), pos2(30.0, 15.0), r));
        assert!(seg_hits_rect(pos2(12.0, 12.0), pos2(14.0, 14.0), r));
        assert!(!seg_hits_rect(pos2(0.0, 0.0), pos2(30.0, 5.0), r));
        assert!(!seg_hits_rect(pos2(0.0, 25.0), pos2(9.0, 40.0), r));
        assert!(!seg_hits_rect(pos2(25.0, 0.0), pos2(25.0, 40.0), r));
    }

    #[test]
    fn a_point_on_the_top_face_is_at_its_height() {
        let mut s = draftcraft_engine::Session::new();
        s.execute("box", &serde_json::json!({"corner1": [0, 0], "corner2": [10, 10], "height": 10})).unwrap();
        let st = s.state().unwrap();
        let scene = Scene::build(&st.doc, (st.uid, st.revision));
        let rect = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
        let v = View3d::new(Vec3::new(-1.0, 1.0, -1.0), Vec2::new(0.0, 5.0), 40.0, VisualStyle::Hidden).unwrap().fitted(&st.doc, 800.0 / 600.0);
        let pr = Proj::new(&v, rect);
        let occ = Occluders::new(&scene, &pr, rect, 1e-5);
        let top = Vec3::new(3.0, 4.0, 10.0);
        let q = face_point(&scene, Some(&occ), &pr, pr.screen(top)).unwrap();
        assert!((q - top).len() < 1e-3, "{q:?}");
        assert!(face_point(&scene, Some(&occ), &pr, pos2(1.0, 1.0)).is_none());
    }

    #[test]
    fn the_cursor_on_a_vertical_line_gives_its_height() {
        let rect = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
        let doc = draftcraft_doc::Drawing::default();
        let v = View3d::new(Vec3::new(-1.0, 1.0, -1.0), Vec2::new(0.0, 0.0), 40.0, VisualStyle::Hidden).unwrap().fitted(&doc, 800.0 / 600.0);
        let pr = Proj::new(&v, rect);
        let base = Vec2::new(2.0, 3.0);
        for z in [0.0, 3.0, -2.5] {
            let got = vertical_z(&pr, pr.screen(Vec3::new(2.0, 3.0, z)), base).unwrap();
            assert!((got - z).abs() < 1e-3, "{got} vs {z}");
        }
        // Looking straight down there is no height to point at.
        let top = View3d::new(Vec3::new(0.0, 0.0, -1.0), Vec2::ZERO, 40.0, VisualStyle::Hidden).unwrap();
        assert!(vertical_z(&Proj::new(&top, rect), pos2(10.0, 10.0), base).is_none());
    }

    #[test]
    fn the_cursor_finds_the_edge_or_face_of_a_solid() {
        let mut s = draftcraft_engine::Session::new();
        s.new_drawing(false);
        s.execute("box", &serde_json::json!({"corner1": [0, 0], "corner2": [10, 10], "height": 10})).unwrap();
        let st = s.state().unwrap();
        let scene = Scene::build(&st.doc, (st.uid, st.revision));
        let rect = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
        let v = View3d::new(Vec3::new(-1.0, 1.0, -1.0), Vec2::new(0.0, 5.0), 40.0, VisualStyle::Hidden).unwrap().fitted(&st.doc, 800.0 / 600.0);
        let pr = Proj::new(&v, rect);
        let occ = Occluders::new(&scene, &pr, rect, 1e-5);
        // Near the middle of the top front edge (10,0,10)-(10,10,10) wherever it shows.
        let mid = Vec3::new(10.0, 5.0, 10.0);
        let near = pr.screen(mid) + egui::vec2(2.0, 1.0);
        match sub_hit(&scene, Some(&occ), &pr, near, SubObject::Edge) {
            Some(SubHit::Edge(a, b, q)) => assert!((q - a).cross(b - a).len() < 1e-6 && (q - mid).len() < 1.5, "{a:?} {b:?} {q:?}"),
            _ => panic!("no edge under the cursor"),
        }
        // Far from every edge there is none.
        assert!(sub_hit(&scene, Some(&occ), &pr, pos2(5.0, 5.0), SubObject::Edge).is_none());
        // The top face lights its four edges.
        let top = pr.screen(Vec3::new(5.0, 5.0, 10.0));
        match sub_hit(&scene, Some(&occ), &pr, top, SubObject::Face) {
            Some(SubHit::Face(e)) => assert_eq!(e.len(), 4),
            _ => panic!("no face under the cursor"),
        }
    }

    #[test]
    fn the_axes_icon_follows_the_ucs() {
        use draftcraft_engine::ucs::UcsFrame;
        let rect = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
        let doc = draftcraft_doc::Drawing::default();
        let v = View3d::new(Vec3::new(-1.0, 1.0, -1.0), Vec2::new(0.0, 0.0), 40.0, VisualStyle::Hidden).unwrap().fitted(&doc, 800.0 / 600.0);
        let pr = Proj::new(&v, rect);
        let world = axis_dirs(&pr, &UcsFrame::new(Vec3::ZERO, Vec3::X, Vec3::Y).unwrap());
        // A UCS standing on the XZ plane: its Y is the world's Z, so its Y arrow is the world's Z arrow.
        let tilted = axis_dirs(&pr, &UcsFrame::new(Vec3::ZERO, Vec3::X, Vec3::Z).unwrap());
        assert!((tilted[1].0 - world[2].0).length() < 1e-3);
        assert!((tilted[1].0 - world[1].0).length() > 1.0);
    }

    #[test]
    fn orbiting_turns_a_model_far_from_the_origin_about_its_middle() {
        let mut s = draftcraft_engine::Session::new();
        s.execute("box", &serde_json::json!({"corner1": [5000, 3000], "corner2": [5010, 3010], "height": 10})).unwrap();
        let st = s.state().unwrap();
        let scene = Scene::build(&st.doc, (st.uid, st.revision));
        let mid = scene.middle().unwrap();
        assert!((mid - Vec3::new(5005.0, 3005.0, 5.0)).len() < 1e-3, "{mid:?}");
        let v = View3d::new(Vec3::new(-1.0, 1.0, -1.0), Vec2::ZERO, 40.0, VisualStyle::Hidden).unwrap().fitted(&st.doc, 1.0);
        let ctx = egui::Context::default();
        ctx.data_mut(|d| d.insert_temp(pivot_id(), mid));
        let o = orbit(&ctx, &v, 50.0, 10.0).unwrap();
        let on_screen = |w: &View3d| w.to_plane(mid).0 - w.center;
        assert!((on_screen(&v) - on_screen(&o)).len() < 1e-6);
    }

    #[test]
    fn a_rubber_band_is_drawn_from_the_session_preview() {
        let mut s = draftcraft_engine::Session::new();
        s.cmdline("line").unwrap();
        s.cmdline("0,0").unwrap();
        let ents = s.preview(Vec2::new(10.0, 5.0));
        let segs = preview_segments(&s.state().unwrap().doc, &ents, 1.0);
        assert!(!segs.is_empty());
        assert!(
            segs.iter().any(|(a, b)| (a.x - 10.0).abs() < 1e-9 && (a.y - 5.0).abs() < 1e-9 || (b.x - 10.0).abs() < 1e-9 && (b.y - 5.0).abs() < 1e-9)
        );
        assert!(preview_segments(&s.state().unwrap().doc, &[], 1.0).is_empty());
    }

    /// Every triangle of the scene faces away from `mid`.
    fn faces_out(scene: &Scene, mid: Vec3) -> bool {
        scene.tris.iter().all(|t| t.n.dot((t.p[0] + t.p[1] + t.p[2]) * (1.0 / 3.0) - mid) > 0.0)
    }

    #[test]
    fn a_mirrored_solid_is_not_drawn_inside_out() {
        // Review of PR 20: the triangles of a mirrored solid faced in.
        let mut s = draftcraft_engine::Session::new();
        let r = s.execute("box", &serde_json::json!({"corner1": [0, 0], "corner2": [10, 10], "height": 10})).unwrap();
        s.execute("mirror", &serde_json::json!({"handles": [r["handle"].clone()], "p1": [0, 0], "p2": [0, 1], "erase": true})).unwrap();
        let st = s.state().unwrap();
        let scene = Scene::build(&st.doc, (st.uid, st.revision));
        assert!(!scene.tris.is_empty());
        assert!(faces_out(&scene, Vec3::new(-5.0, 5.0, 5.0)));
    }

    #[test]
    fn a_solid_in_a_block_is_drawn_in_3d() {
        // Review of PR 20: solids inside blocks were drawn flat in the 3D view.
        let mut s = draftcraft_engine::Session::new();
        let r = s.execute("box", &serde_json::json!({"corner1": [0, 0], "corner2": [10, 10], "height": 10})).unwrap();
        s.execute("block", &serde_json::json!({"name": "CUBE", "base": [0, 0], "handles": [r["handle"].clone()], "keep": "delete"})).unwrap();
        s.execute("insert", &serde_json::json!({"name": "CUBE", "at": [100, 0], "scale": [1, -1]})).unwrap();
        let st = s.state().unwrap();
        let scene = Scene::build(&st.doc, (st.uid, st.revision));
        assert_eq!(scene.solids.len(), 1);
        assert!(!scene.tris.is_empty());
        // Where the reference puts it, mirrored by its Y scale (its Z scale is its X one), with its height.
        assert!(scene.tris.iter().flat_map(|t| t.p).all(|p| (100.0 - 1e-9..=110.0 + 1e-9).contains(&p.x) && (-10.0 - 1e-9..=1e-9).contains(&p.y)));
        assert!(scene.tris.iter().flat_map(|t| t.p).any(|p| (p.z - 10.0).abs() < 1e-9));
        assert!(faces_out(&scene, Vec3::new(105.0, -5.0, 5.0)));
        // Its edges are 3D edges of the solid, not its plan drawn flat.
        assert!(scene.segs.iter().all(|g| g.solid.is_some()), "flat segments of the block's solid");
    }

    /// The 3D view drew every solid, whatever its layer, and one the plan view leaves out in white.
    #[test]
    fn solids_the_plan_view_does_not_show_are_not_in_the_3d_view() {
        let mut s = draftcraft_engine::Session::new();
        let cube = |s: &mut draftcraft_engine::Session, x: f64| {
            let r = s.execute("box", &serde_json::json!({"corner1": [x, 0], "corner2": [x + 10.0, 10], "height": 10})).unwrap();
            Handle::parse_hex(r["handle"].as_str().unwrap()).unwrap()
        };
        let [red, off, frozen, hidden, inner] = [0.0, 20.0, 40.0, 60.0, 80.0].map(|x| cube(&mut s, x));
        s.execute("block", &serde_json::json!({"name": "CUBE", "base": [80, 0], "handles": [format!("{:X}", inner.0)], "keep": "delete"})).unwrap();
        let mut reference = |x: f64| {
            let r = s.execute("insert", &serde_json::json!({"name": "CUBE", "at": [x, 0]})).unwrap();
            Handle::parse_hex(r["handle"].as_str().unwrap()).unwrap()
        };
        let (red_block, frozen_block) = (reference(100.0), reference(120.0));
        let mut d = Drawing::clone(&s.state().unwrap().doc);
        for (layer, color, objects) in [("Red", 1, [red, red_block]), ("Off", 3, [off, off]), ("Frozen", 5, [frozen, frozen_block])] {
            d.ensure_layer(layer);
            d.layer_mut(layer).unwrap().color = draftcraft_color::Color::Index(color);
            for h in objects {
                d.modify_entity(h, |e| e.common.layer = layer.into()).unwrap();
            }
        }
        d.layer_mut("Off").unwrap().on = false;
        d.layer_mut("Frozen").unwrap().frozen = true;
        d.hidden_objects.insert(hidden);
        let scene = Scene::build(&d, (1, 1));
        // The red box and the block on the red layer, whose box (on layer 0) takes its colour.
        let shown: Vec<(Handle, Rgb, bool)> = scene.solids.iter().map(|s| (s.handle, s.color, s.aci7)).collect();
        assert_eq!(shown, [(red, Rgb(255, 0, 0), false), (red_block, Rgb(255, 0, 0), false)]);
        // All of them back: the layers on and thawed, nothing hidden.
        d.layer_mut("Off").unwrap().on = true;
        d.layer_mut("Frozen").unwrap().frozen = false;
        d.hidden_objects.clear();
        assert_eq!(Scene::build(&d, (1, 2)).solids.len(), 6);
    }

    #[test]
    fn objects_off_the_xy_plane_are_drawn_where_they_are() {
        // Handoff A12: 3D objects were drawn flattened onto Z = 0.
        let mut s = draftcraft_engine::Session::new();
        s.execute("line", &serde_json::json!({"points": [[0, 0, 0], [0, 0, 50]]})).unwrap();
        let st = s.state().unwrap();
        let mut d: Drawing = (*st.doc).clone();
        d.add(
            &Space::Model,
            draftcraft_doc::Common::default(),
            EntityKind::Circle(draftcraft_doc::Circle { center: Vec3::new(100.0, 0.0, 12.0), radius: 5.0 }),
        )
        .unwrap();
        let face = draftcraft_doc::Face3d {
            corners: [Vec3::new(0.0, 0.0, 0.0), Vec3::new(50.0, 0.0, 0.0), Vec3::new(50.0, 50.0, 20.0), Vec3::new(0.0, 50.0, 20.0)],
            hidden_edges: 0,
        };
        d.add(&Space::Model, draftcraft_doc::Common::default(), EntityKind::Face3d(face)).unwrap();
        let thick = draftcraft_doc::Common { thickness: 30.0, ..draftcraft_doc::Common::default() };
        d.add(&Space::Model, thick, EntityKind::Circle(draftcraft_doc::Circle { center: Vec3::new(200.0, 0.0, 0.0), radius: 20.0 })).unwrap();
        let scene = Scene::build(&d, (1, 1));
        let top = |pred: &dyn Fn(&Seg) -> bool| scene.segs.iter().filter(|g| pred(g)).fold(f64::MIN, |m, g| m.max(g.a.z).max(g.b.z));
        // The vertical line stands up, the circle sits at its height, the extruded circle has
        // its top 30 up.
        assert!((top(&|g| g.a.x.abs() < 1e-9 && g.b.x.abs() < 1e-9 && g.a.y.abs() < 1e-9) - 50.0).abs() < 1e-9);
        assert!(scene.segs.iter().filter(|g| g.a.x > 90.0 && g.a.x < 110.0).all(|g| (g.a.z - 12.0).abs() < 1e-9));
        assert!((top(&|g| g.a.x > 170.0) - 30.0).abs() < 1e-9);
        // The 3D face and the extruded circle hide what is behind them, like solids.
        assert_eq!(scene.solids.len(), 2);
        assert!(scene.tris.iter().flat_map(|t| t.p).any(|p| (p.z - 20.0).abs() < 1e-9));
    }

    #[test]
    fn faces_off_the_view_hide_nothing_at_its_border() {
        // Review of PR 20: triangles off screen were clamped into the border cells, where they
        // hid edges they are nowhere near.
        let mut s = draftcraft_engine::Session::new();
        s.execute("box", &serde_json::json!({"corner1": [0, 0], "corner2": [10, 10], "height": 10})).unwrap();
        let st = s.state().unwrap();
        let scene = Scene::build(&st.doc, (st.uid, st.revision));
        let rect = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
        // Looking down at a spot far to the right of the box: the box is off the left edge.
        let v = View3d::new(Vec3::new(0.0, 0.0, -1.0), Vec2::new(1000.0, 5.0), 40.0, VisualStyle::Hidden).unwrap();
        let pr = Proj::new(&v, rect);
        assert!(pr.screen(Vec3::new(10.0, 5.0, 10.0)).x < 0.0);
        let occ = Occluders::new(&scene, &pr, rect, 1e-5);
        assert!(occ.cells.iter().all(Vec::is_empty));
        assert!(occ.cell(pos2(-5.0, 300.0)).is_none() && occ.cell(pos2(10_000.0, 300.0)).is_none());
        assert!(!occ.hidden(pos2(1.0, 300.0), 1e9));
    }

    /// The CPU painter against the 3D view's target (3D-roadmap.md, G5: 10,000 faces drawn
    /// smoothly): a grid of boxes, 6 faces each, painted in every visual style at a desktop
    /// size, as an orbit repaints it every frame, then the faces' picture alone on a screen of one
    /// and of two pixels per point, for the boxes and for spheres up to [`MAX_TRIANGLES`].
    /// Timings only; run it in release:
    /// `cargo test --release -p draftcraft-ui-egui --features solids --lib paint_10k_faces -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn paint_10k_faces() {
        let mut s = draftcraft_engine::Session::new();
        let side = 41; // 41 × 41 boxes: 10,086 faces.
        for i in 0..side {
            for j in 0..side {
                let (x, y) = (f64::from(i) * 15.0, f64::from(j) * 15.0);
                s.execute("box", &serde_json::json!({"corner1": [x, y], "corner2": [x + 10.0, y + 10.0], "height": 10})).unwrap();
            }
        }
        let st = s.state().unwrap();
        let t = std::time::Instant::now();
        let scene = Scene::build(&st.doc, (st.uid, st.revision));
        println!("scene: {} triangles, {} edge segments, built in {:?}", scene.tris.len(), scene.segs.len(), t.elapsed());
        let rect = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(1600.0, 900.0));
        let none = std::collections::HashSet::new();
        for style in [VisualStyle::Wireframe, VisualStyle::Hidden, VisualStyle::Conceptual, VisualStyle::Realistic] {
            let v = View3d::new(Vec3::new(-1.0, 1.0, -1.0), Vec2::new(300.0, 300.0), 900.0, style).unwrap().fitted(&st.doc, 16.0 / 9.0);
            let mut best = std::time::Duration::MAX;
            let mut shapes = 0;
            let mut buffers = PictureBuffers::default();
            for k in 0..5 {
                // A slightly different view each time, as an orbit paints.
                let w = v.orbited(f64::from(k) * 0.01, 0.0).unwrap();
                let pr = Proj::new(&w, rect);
                let t = std::time::Instant::now();
                if style.fills() {
                    let size = picture_size(rect, 1.0, 8192, MAX_MOVING_PICTURE);
                    let picture = faces_picture(&scene, &w, &pr, rect, size, Color32::BLACK, &mut buffers);
                    assert_eq!(picture.size, [1600, 900]);
                }
                let (sh, _) = paint(&scene, &w, &pr, rect, &none, Color32::WHITE, Color32::BLACK, None);
                best = best.min(t.elapsed());
                shapes = sh.len();
            }
            println!("{style:?}: {shapes} shapes, {best:?} a frame (best of 5)");
        }
        let mut balls = draftcraft_engine::Session::new();
        for i in 0..20 {
            for j in 0..20 {
                let (x, y) = (f64::from(i) * 15.0, f64::from(j) * 15.0);
                balls.execute("sphere", &serde_json::json!({"center": [x, y, 5], "radius": 6})).unwrap();
            }
        }
        let st_balls = balls.state().unwrap();
        let spheres = Scene::build(&st_balls.doc, (st_balls.uid, st_balls.revision));
        for (name, scene, doc) in [("boxes", &scene, &st.doc), ("spheres", &spheres, &st_balls.doc)] {
            println!("{name}: {} triangles", scene.tris.len());
            let v = View3d::new(Vec3::new(-1.0, 1.0, -1.0), Vec2::ZERO, 900.0, VisualStyle::Realistic).unwrap().fitted(doc, 16.0 / 9.0);
            // Best of 5 pictures of `size` in an orbit, with fresh buffers each time or the same ones.
            let time = |size: [usize; 2], keep: bool| {
                let mut buffers = PictureBuffers::default();
                let mut best = std::time::Duration::MAX;
                for k in 0..5 {
                    if !keep {
                        buffers = PictureBuffers::default();
                    }
                    let w = v.orbited(f64::from(k) * 0.01, 0.0).unwrap();
                    let pr = Proj::new(&w, rect);
                    let t = std::time::Instant::now();
                    let picture = faces_picture(scene, &w, &pr, rect, size, Color32::BLACK, &mut buffers);
                    best = best.min(t.elapsed());
                    drop(picture);
                }
                best
            };
            for density in [1.0f32, 2.0] {
                let before = picture_size(rect, density, 16_384, 16_000_000);
                let still = picture_size(rect, density, 16_384, MAX_PICTURE);
                let moving = picture_size(rect, density.min(1.0), 16_384, MAX_MOVING_PICTURE);
                println!(
                    "  {density} px/pt: before {before:?} fresh buffers {:?}; still {still:?} {:?}; moving {moving:?} {:?}",
                    time(before, false),
                    time(still, true),
                    time(moving, true)
                );
            }
        }
    }

    /// Review of step 27's screenshots: in Hidden a sphere's outline came out in dashes, its own
    /// facets beside the rim hiding it. Its outline is now drawn whole; one behind a box still
    /// hides behind it.
    #[test]
    fn a_spheres_outline_is_whole_in_hidden() {
        let mut s = draftcraft_engine::Session::new();
        s.execute("sphere", &serde_json::json!({"center": [0, 0, 0], "radius": 20})).unwrap();
        let st = s.state().unwrap();
        let scene = Scene::build(&st.doc, (st.uid, st.revision));
        let rect = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
        let v = View3d::new(Vec3::new(0.0, 1.0, 0.0), Vec2::new(0.0, 0.0), 60.0, VisualStyle::Hidden).unwrap();
        let pr = Proj::new(&v, rect);
        let occ = Occluders::new(&scene, &pr, rect, pr.depth_eps(scene_size(&scene) * 1e-6 + 1e-9));
        let (mut want, mut drawn) = (0.0f32, 0.0f32);
        for (a, b, t1, t2) in &scene.smooth {
            let (x, y) = (&scene.tris[*t1 as usize], &scene.tris[*t2 as usize]);
            if pr.faces(x.n, *a) == pr.faces(y.n, *a) {
                continue;
            }
            want += pr.screen(*a).distance(pr.screen(*b));
            let mut shapes = Vec::new();
            visible_pieces(&pr, Some(&occ), *a, *b, (*b - *a).len(), Stroke::new(1.0, Color32::WHITE), &mut shapes);
            for sh in shapes {
                if let Shape::LineSegment { points: [p, q], .. } = sh {
                    drawn += p.distance(q);
                }
            }
        }
        assert!(want > 100.0 && drawn >= want * 0.99, "outline {want} drawn {drawn}");
        // Behind a box in front of it, most of its outline is hidden still.
        s.execute("box", &serde_json::json!({"corner1": [-30, -40], "corner2": [30, -35], "height": 30})).unwrap();
        let st = s.state().unwrap();
        let scene = Scene::build(&st.doc, (st.uid, st.revision));
        let occ = Occluders::new(&scene, &pr, rect, pr.depth_eps(scene_size(&scene) * 1e-6 + 1e-9));
        let mut hidden_drawn = 0.0f32;
        for (a, b, t1, t2) in &scene.smooth {
            let (x, y) = (&scene.tris[*t1 as usize], &scene.tris[*t2 as usize]);
            if pr.faces(x.n, *a) == pr.faces(y.n, *a) {
                continue;
            }
            let mut shapes = Vec::new();
            visible_pieces(&pr, Some(&occ), *a, *b, (*b - *a).len(), Stroke::new(1.0, Color32::WHITE), &mut shapes);
            for sh in shapes {
                if let Shape::LineSegment { points: [p, q], .. } = sh {
                    hidden_drawn += p.distance(q);
                }
            }
        }
        assert!(hidden_drawn < want * 0.5, "behind the box: {hidden_drawn} of {want}");
    }

    #[test]
    fn a_repaint_reuses_what_was_painted() {
        // Review of PR 20: every repaint sorted the faces and cut the edges again.
        let mut s = draftcraft_engine::Session::new();
        s.execute("box", &serde_json::json!({"corner1": [0, 0], "corner2": [10, 10], "height": 10})).unwrap();
        let st = s.state().unwrap();
        let scene = Scene::build(&st.doc, (st.uid, st.revision));
        let rect = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
        let v = View3d::new(Vec3::new(-1.0, 1.0, -1.0), Vec2::new(0.0, 5.0), 40.0, VisualStyle::Conceptual).unwrap();
        let pr = Proj::new(&v, rect);
        let none = std::collections::HashSet::new();
        let key = PaintKey { scene: scene.key, view: v, rect, density: 1.0, selection: selection_key(&none), bg: Color32::BLACK };
        let ctx = egui::Context::default();
        let a = painted(&ctx, &scene, &key, &pr, &none, Color32::WHITE);
        let b = painted(&ctx, &scene, &key, &pr, &none, Color32::WHITE);
        assert!(Arc::ptr_eq(&a.shapes, &b.shapes));
        assert!(a.occ.is_some());
        // Another view paints again.
        let key2 = PaintKey { view: v.orbited(10.0, 0.0).unwrap(), ..key };
        let c = painted(&ctx, &scene, &key2, &pr, &none, Color32::WHITE);
        assert!(!Arc::ptr_eq(&a.shapes, &c.shapes));
    }

    #[test]
    fn a_visible_corner_and_face_centre_of_a_solid_snap_in_a_shaded_view() {
        use draftcraft_engine::snap::mode3d;
        let mut s = draftcraft_engine::Session::new();
        s.execute("box", &serde_json::json!({"corner1": [0, 0], "corner2": [10, 10], "height": 10})).unwrap();
        let st = s.state().unwrap();
        let scene = Scene::build(&st.doc, (st.uid, st.revision));
        assert!(scene.snaps.iter().any(|p| p.kind == mode3d::VERTEX), "{:?}", scene.snaps.len());
        let rect = Rect::from_min_size(pos2(0.0, 206.0), egui::vec2(1476.0, 691.0));
        let v = View3d::new(Vec3::new(1.0, 1.0, -1.0), Vec2::new(0.0, 0.0), 40.0, VisualStyle::ShadedWithEdges).unwrap();
        let v = v.fitted(&st.doc, 1476.0 / 691.0);
        let pr = Proj::new(&v, rect);
        let none = std::collections::HashSet::new();
        let key = PaintKey { scene: scene.key, view: v, rect, density: 1.0, selection: selection_key(&none), bg: Color32::BLACK };
        let ctx = egui::Context::default();
        let painted = painted(&ctx, &scene, &key, &pr, &none, Color32::WHITE);
        let occ = painted.occ.as_deref();
        let on = mode3d::DEFAULT & !mode3d::OFF;
        let at = |p: Vec3, mode: u32| {
            let q = pr.screen(p) + egui::vec2(2.0, 1.0);
            super::super::snap3d::pick(
                &scene.snaps,
                mode,
                q,
                10.0,
                |p| (pr.screen(p), pr.depth(p)),
                |q, z| occ.is_some_and(|o| o.hidden(q, z)),
                || None,
            )
        };
        // The viewer is south-west of the box and above: the corner (0, 0, 10) is in sight.
        let corner = at(Vec3::new(0.0, 0.0, 10.0), on).expect("the corner snaps");
        assert_eq!(corner.kind, mode3d::VERTEX);
        assert!((corner.p - Vec3::new(0.0, 0.0, 10.0)).len() < 1e-9);
        let top = at(Vec3::new(5.0, 5.0, 10.0), on).expect("the top face's centre snaps");
        assert!((top.p - Vec3::new(5.0, 5.0, 10.0)).len() < 1e-9, "{:?}", top.p);
        // The far bottom corner is exactly behind the near top one: the one in front is taken.
        let behind = at(Vec3::new(10.0, 10.0, 0.0), mode3d::VERTEX).expect("the corner in front");
        assert!((behind.p - Vec3::new(0.0, 0.0, 10.0)).len() < 1e-9, "{:?}", behind.p);
    }

    /// Several solids, curved ones among them (the smoke test's drawing): the box's corner and
    /// the boss's top face centre still snap.
    #[test]
    fn snaps_among_several_curved_solids() {
        use draftcraft_engine::snap::mode3d;
        use serde_json::json;
        let mut s = draftcraft_engine::Session::new();
        let h = |v: serde_json::Value| v["handle"].clone();
        let r = h(s.execute("rectang", &json!({"p1": [0, 0], "p2": [100, 60]})).unwrap());
        let b = h(s.execute("presspull", &json!({"handle": r, "height": 20})).unwrap());
        let c = h(s.execute("circle", &json!({"center": [75, 30], "radius": 8})).unwrap());
        s.execute("3dmove", &json!({"handles": [c], "from": [0, 0, 0], "to": [0, 0, 20]})).unwrap();
        assert_eq!(h(s.execute("presspull", &json!({"handle": c, "height": 15})).unwrap()), b);
        let a = h(s.execute("arc", &json!({"p1": [150, 0], "p2": [200, 50], "p3": [250, 0]})).unwrap());
        let p = h(s.execute("circle", &json!({"center": [150, 0], "radius": 5})).unwrap());
        s.execute("sweep", &json!({"handles": [p], "path": a})).unwrap();
        let st = s.state().unwrap();
        let scene = Scene::build(&st.doc, (st.uid, st.revision));
        let rect = Rect::from_min_size(pos2(0.0, 206.0), egui::vec2(1476.0, 691.0));
        let v = View3d::new(Vec3::new(1.0, 1.0, -1.0), Vec2::new(0.0, 0.0), 40.0, VisualStyle::ShadedWithEdges).unwrap();
        let v = v.fitted(&st.doc, 1476.0 / 691.0);
        let pr = Proj::new(&v, rect);
        let none = std::collections::HashSet::new();
        let key = PaintKey { scene: scene.key, view: v, rect, density: 1.0, selection: selection_key(&none), bg: Color32::BLACK };
        let painted = painted(&egui::Context::default(), &scene, &key, &pr, &none, Color32::WHITE);
        let occ = painted.occ.as_deref();
        let on = mode3d::DEFAULT & !mode3d::OFF;
        let at = |p: Vec3| {
            let q = pr.screen(p) + egui::vec2(2.0, 1.0);
            super::super::snap3d::pick(
                &scene.snaps,
                on,
                q,
                10.0,
                |p| (pr.screen(p), pr.depth(p)),
                |q, z| occ.is_some_and(|o| o.hidden(q, z)),
                || None,
            )
        };
        let n = scene.snaps.len();
        let corner = at(Vec3::new(0.0, 60.0, 20.0)).unwrap_or_else(|| panic!("the box's corner, of {n} snaps"));
        assert!((corner.p - Vec3::new(0.0, 60.0, 20.0)).len() < 1e-6, "{:?}", corner.p);
        let top = at(Vec3::new(75.0, 30.0, 35.0)).unwrap_or_else(|| panic!("the boss's top, of {n} snaps"));
        assert!((top.p - Vec3::new(75.0, 30.0, 35.0)).len() < 1e-6, "{:?}", top.p);
    }

    /// A wide plate with bars just under it: filled back to front by the faces' middles, the bars
    /// came out in specks all over the plate.
    #[test]
    fn a_solid_behind_another_does_not_show_through_it() {
        let mut s = draftcraft_engine::Session::new();
        s.execute("box", &serde_json::json!({"corner1": [0, 0], "corner2": [204, 240], "height": 4})).unwrap();
        for i in 0..12 {
            let y = f64::from(i) * 20.0 + 8.0;
            let bar = s.execute("box", &serde_json::json!({"corner1": [4, y], "corner2": [190, y + 4.0], "height": 6})).unwrap();
            s.execute("3dmove", &serde_json::json!({"handles": [bar["handle"].clone()], "from": [0, 0, 0], "to": [0, 0, -7]})).unwrap();
        }
        let st = s.state().unwrap();
        let mut scene = Scene::build(&st.doc, (st.uid, st.revision));
        assert_eq!(scene.solids.len(), 13);
        for (i, solid) in scene.solids.iter_mut().enumerate() {
            (solid.color, solid.aci7) = (if i == 0 { Rgb(0, 255, 0) } else { Rgb(255, 0, 0) }, false);
        }
        let rect = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(1400.0, 800.0));
        // How many pixels show the plate (green) and the bars (red).
        let count = |dir: Vec3, perspective: bool| {
            let v = View3d::new(dir, Vec2::ZERO, 100.0, VisualStyle::Realistic).unwrap();
            let v = View3d { perspective, ..v }.fitted(&st.doc, 1400.0 / 800.0);
            let size = picture_size(rect, 1.0, 8192, MAX_PICTURE);
            let p = faces_picture(&scene, &v, &Proj::new(&v, rect), rect, size, Color32::BLACK, &mut PictureBuffers::default());
            let of = |f: fn(&Color32) -> bool| p.pixels.iter().filter(|c| f(c)).count();
            (of(|c| c.g() > 0), of(|c| c.r() > 0))
        };
        for perspective in [false, true] {
            for (x, y) in [(-1.0, 1.0), (1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (-0.3, 1.0)] {
                let (plate, bars) = count(Vec3::new(x, y, -1.0), perspective);
                // From above, the plate covers them but for what stands out past its near edge.
                assert!(plate > 100_000, "{plate}");
                assert!(bars < 50 + plate / 200, "{bars} pixels of bars through {plate} of plate, from {x}, {y}");
            }
            // From below they are in front of it.
            let (plate, bars) = count(Vec3::new(-1.0, 1.0, 1.0), perspective);
            assert!(bars > 10_000 && plate > 10_000, "{bars} {plate}");
        }
    }

    #[test]
    fn a_triangle_covers_the_pixels_whose_centres_it_holds_once_each() {
        // Two triangles of a square from (1, 1) to (5, 4), sharing its diagonal.
        let (a, b, c, d) = ([1.0, 1.0, 0.0], [5.0, 1.0, 4.0], [5.0, 4.0, 4.0], [1.0, 4.0, 0.0]);
        let mut seen = vec![None; 48];
        for t in [[a, b, c], [a, c, d]] {
            each_pixel(&t, [8, 6], |i, z| seen[i] = Some(z));
        }
        for (i, z) in seen.iter().enumerate() {
            let (x, y) = (i % 8, i / 8);
            let inside = (1..5).contains(&x) && (1..4).contains(&y);
            assert_eq!(z.is_some(), inside, "{x} {y}");
            if let Some(z) = z {
                assert!((z - (x as f64 + 0.5 - 1.0)).abs() < 1e-9, "{x} {y}: {z}");
            }
        }
        // Partly or wholly off the picture, flat, or no numbers at all: no pixel outside it.
        for t in [
            [[-1e9, -1e9, 0.0], [1e9, -1e9, 0.0], [0.0, 1e9, 1.0]],
            [[20.0, 20.0, 0.0], [30.0, 20.0, 0.0], [20.0, 30.0, 0.0]],
            [[1.0, 1.0, 0.0], [3.0, 3.0, 0.0], [5.0, 5.0, 0.0]],
            [[f64::NAN, 1.0, 0.0], [3.0, f64::INFINITY, 0.0], [5.0, 5.0, f64::NAN]],
        ] {
            each_pixel(&t, [8, 6], |i, z| assert!(i < 48 && z.is_finite()));
        }
        assert_eq!(picture_size(Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(1000.0, 500.0)), 1.5, 8192, MAX_PICTURE), [1500, 750]);
        assert_eq!(picture_size(Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(9000.0, 10.0)), 1.0, 4096, MAX_PICTURE), [4096, 10]);
        for cap in [MAX_PICTURE, MAX_MOVING_PICTURE] {
            let [w, h] = picture_size(Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(9000.0, 9000.0)), 2.0, 1 << 20, cap);
            assert!(w * h <= cap && w * h > cap * 9 / 10, "{w} {h}");
        }
    }

    /// The faces' picture was drawn on the CPU at the screen's own pixels on every frame of an
    /// orbit, in fresh buffers each time. While the view moves it now has at most one pixel per
    /// point, drawn over the pixels of the one before; once the view has been still for a moment
    /// it is drawn again at the screen's pixels and the buffers go. A drawing without faces draws
    /// no picture.
    #[test]
    fn a_moving_view_draws_its_faces_coarser_until_it_stops() {
        let mut s = draftcraft_engine::Session::new();
        s.execute("box", &serde_json::json!({"corner1": [0, 0], "corner2": [10, 10], "height": 10})).unwrap();
        let st = s.state().unwrap();
        let scene = Scene::build(&st.doc, (st.uid, st.revision));
        let rect = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
        let v = View3d::new(Vec3::new(-1.0, 1.0, -1.0), Vec2::new(0.0, 5.0), 40.0, VisualStyle::Conceptual).unwrap();
        let none = std::collections::HashSet::new();
        let ctx = egui::Context::default();
        let id = egui::Id::unique("a moving view");
        // One frame at `time` seconds, on a screen of two pixels per point: the size of the faces'
        // picture and where its pixels are.
        let frame = |scene: &Scene, time: f64, v: View3d| {
            let key = PaintKey { scene: scene.key, view: v, rect, density: 2.0, selection: selection_key(&none), bg: Color32::BLACK };
            let mut size = None;
            ctx.run_pass(egui::RawInput { time: Some(time), ..Default::default() }, |ctx| {
                let p = painted_in(ctx, id, scene, &key, &Proj::new(&v, rect), &none, Color32::WHITE);
                size = p.faces.as_ref().map(TextureHandle::size);
            })
            .drop_without_applying_deltas();
            let pixels =
                ctx.data_mut(|d| d.get_temp_mut_or_default::<PictureBuffers>(id.with("faces")).last.as_ref().map(|l| l.pixels.as_ptr() as usize));
            (size, pixels)
        };
        let (full, rough) = (Some([1600, 1200]), Some([800, 600]));
        assert_eq!(frame(&scene, 0.0, v), (full, None), "a still view keeps no buffers");
        let (o1, o2) = (v.orbited(5.0, 0.0).unwrap(), v.orbited(10.0, 0.0).unwrap());
        let (size, first) = frame(&scene, 0.02, o1);
        assert_eq!(size, rough, "orbiting");
        let (size, second) = frame(&scene, 0.04, o2);
        assert_eq!(size, rough, "orbiting on");
        assert!(first.is_some() && first == second, "the picture before's pixels are drawn over");
        assert_eq!(frame(&scene, 0.1, o2), (rough, second), "just stopped");
        assert_eq!(frame(&scene, 0.04 + SETTLE + 0.01, o2), (full, None), "stopped a moment");
        assert_eq!(frame(&scene, 1.0, o2), (full, None));
        // Nothing with faces: no picture, and its buffers go.
        let mut s = draftcraft_engine::Session::new();
        s.execute("line", &serde_json::json!({"points": [[0, 0], [10, 10]]})).unwrap();
        let st = s.state().unwrap();
        let flat = Scene::build(&st.doc, (st.uid, st.revision));
        assert!(flat.tris.is_empty());
        assert_eq!(frame(&flat, 2.0, o2), (None, None));
    }

    #[test]
    fn long_faces_are_painted_in_pieces_within_a_budget() {
        let rect = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
        let v = View3d::new(Vec3::new(1.0, 1.0, -1.0), Vec2::new(0.0, 0.0), 1.0, VisualStyle::Shaded).unwrap();
        let pr = Proj::new(&v, rect);
        let t = [Vec3::new(0.0, 0.0, 0.0), Vec3::new(2000.0, 0.0, 0.0), Vec3::new(0.0, 10.0, 0.0)];
        let mut out = Vec::new();
        let mut budget = MAX_PIECES;
        pieces(t, &pr, &mut budget, &mut out);
        assert!(out.len() > 1);
        // The pieces cover the triangle: their areas add up to its own.
        let area = |t: &[Vec3; 3]| (t[1] - t[0]).cross(t[2] - t[0]).len() / 2.0;
        let sum: f64 = out.iter().map(area).sum();
        assert!((sum - area(&t)).abs() < 1e-6 * area(&t), "{sum}");
        // No budget left: the triangle as it is.
        let (mut none, mut one) = (0, Vec::new());
        pieces(t, &pr, &mut none, &mut one);
        assert_eq!(one.len(), 1);
        // A hostile triangle: no endless cutting.
        let mut b = 10;
        let mut out = Vec::new();
        pieces([Vec3::new(f64::NAN, 0.0, 0.0), Vec3::new(1e300, 0.0, 0.0), Vec3::new(0.0, 1e300, 0.0)], &pr, &mut b, &mut out);
        assert!(out.len() <= 11);
    }

    /// Whether any painted text in `shapes` is `text`.
    fn paints_text(shapes: &[egui::epaint::ClippedShape], text: &str) -> bool {
        fn walk(s: &Shape, text: &str) -> bool {
            match s {
                Shape::Text(t) => t.galley.text() == text,
                Shape::Vec(v) => v.iter().any(|s| walk(s, text)),
                _ => false,
            }
        }
        shapes.iter().any(|c| walk(&c.shape, text))
    }

    /// Orbiting out of the plan view keeps the command line: it is drawn over the 3D view, takes
    /// typing and starts the command typed. The grid (F7) shows in the 3D view too.
    #[test]
    fn the_command_line_and_the_grid_stay_after_an_orbit() {
        use egui::{Event, Modifiers, PointerButton};
        use egui_kittest::Harness;

        let mut app = crate::CadApp::new(draftcraft_engine::Session::new(), crate::Services::default());
        app.canvas.zoom_pending = false;
        app.session.execute("box", &serde_json::json!({"corner1": [0, 0], "corner2": [10, 10], "height": 10})).unwrap();
        app.session.execute("vpoint.seiso", &serde_json::json!({})).unwrap();
        app.session.settings.gridmode = true;
        app.ui.show_command_line = true;
        let mut hs = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_ui_state(
            |ui, app: &mut crate::CadApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
        hs.run_steps(4);
        let rect = hs.state().canvas.rect.expect("the drawing area is laid out");
        let before = hs.state().session.view3d().expect("a 3D view");
        // Shift + middle drag across the middle of the view orbits it.
        let from = rect.center() + egui::vec2(-60.0, -40.0);
        hs.event(Event::ModifiersChanged(Modifiers::SHIFT));
        hs.event(Event::PointerMoved(from));
        hs.run_steps(1);
        hs.event(Event::PointerButton { pos: from, button: PointerButton::Middle, pressed: true, modifiers: Modifiers::SHIFT });
        hs.run_steps(1);
        for k in 1..=6 {
            hs.event(Event::PointerMoved(from + egui::vec2(20.0 * k as f32, 8.0 * k as f32)));
            hs.run_steps(1);
            // During the orbit the command bar is drawn.
            assert!(paints_text(&hs.output().shapes, ">_"), "the command line shows while orbiting");
        }
        let to = from + egui::vec2(120.0, 48.0);
        hs.event(Event::PointerButton { pos: to, button: PointerButton::Middle, pressed: false, modifiers: Modifiers::SHIFT });
        hs.event(Event::ModifiersChanged(Modifiers::NONE));
        hs.run_steps(2);
        let after = hs.state().session.view3d().expect("still a 3D view");
        assert_ne!(before.dir, after.dir, "the drag orbited the view");
        assert!(paints_text(&hs.output().shapes, ">_"), "the command line shows after orbiting");
        // The grid is drawn behind the model.
        let pr = Proj::new(&after, rect);
        assert!(
            !grid::lines(
                &pr,
                rect,
                &after,
                &draftcraft_engine::ucs::UcsFrame::WORLD,
                &grid::Rule { unit: 10.0, major: 5, iso: false, minor_color: Color32::GRAY, major_color: Color32::WHITE }
            )
            .is_empty()
        );
        // Typing reaches the command line and Enter starts the command.
        hs.event(Event::PointerMoved(rect.center()));
        hs.event(Event::Text("line".into()));
        hs.run_steps(1);
        assert_eq!(hs.state().cmd.buffer, "line");
        hs.key_press(egui::Key::Enter);
        hs.run_steps(2);
        assert_eq!(hs.state().session.running.as_ref().map(|r| r.id.as_str()), Some("line"));
        assert!(paints_text(&hs.output().shapes, ">_"));
        // The crosshair's point is the one a typed partial entry is completed from.
        hs.event(Event::PointerMoved(rect.center() + egui::vec2(5.0, 5.0)));
        hs.run_steps(1);
        let under = hs.state().canvas.cursor.expect("a point under the crosshair in the 3D view");
        assert!(under.is_finite());
        assert_eq!(hs.state().session.cursor, under);
        // With the navigation bar's hand up, Escape puts the hand down and leaves the command running.
        let ctx = hs.ctx.clone();
        crate::canvas::view3d_overlay::set_pan_tool(&ctx, true);
        hs.key_press(egui::Key::Escape);
        hs.run_steps(1);
        assert!(!crate::canvas::view3d_overlay::pan_tool(&ctx));
        assert_eq!(hs.state().session.running.as_ref().map(|r| r.id.as_str()), Some("line"));
        // A second Escape cancels it, as in the plan view.
        hs.key_press(egui::Key::Escape);
        hs.run_steps(2);
        assert!(hs.state().session.running.is_none());
    }
}
