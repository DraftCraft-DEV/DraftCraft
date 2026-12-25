//! The 3D view of model space (VPOINT, 3DORBIT, VSCURRENT; PLAN goes back to the plan view):
//! which way the model is seen, how it is framed, and the visual style it is drawn in
//! (docs/solids.md, S4).
//!
//! The view is orthographic. Points are seen on the view plane through the drawing's origin:
//! a point's place on that plane (`to_plane`) is in drawing units, and `center`/`height` frame it
//! on screen exactly as [`crate::View`] frames the plan view.

use draftcraft_doc::{Drawing, EntityKind, Space, TileView3d};
use draftcraft_geom::{Mat4, Vec2, Vec3};
use draftcraft_render::wire3d::Placement;

/// The gizmos offered for objects selected in a 3D view (DEFAULTGIZMO).
pub use crate::cmd::modify3d::GIZMOS;
/// The preset views (View ▸ 3D Views) as (command id, label), and the one a direction is.
pub use crate::cmd::solids::look::{PRESET_VIEWS, preset_of};

/// How the 3D view draws solids (VSCURRENT): the drawing keeps it with a viewport's view.
pub use draftcraft_doc::VisualStyle;

/// A 3D view of model space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View3d {
    /// The direction the viewer looks along (unit).
    pub dir: Vec3,
    /// The view plane's centre on screen, in its own coordinates ([`View3d::to_plane`]).
    pub center: Vec2,
    /// How much of the view plane the screen shows, top to bottom, in drawing units.
    pub height: f64,
    pub style: VisualStyle,
    /// What screen up is made from: the drawing's Z (the usual), or the UCS's Y in the plan view of a UCS.
    pub up: Vec3,
    /// Seen in perspective (PERSPECTIVE): the eye is [`View3d::lens`] times the view's height in
    /// front of the focal plane, which is at depth `focus` and shows `height` top to bottom.
    pub perspective: bool,
    /// The depth (along `dir`) of the focal plane, for a perspective view.
    pub focus: f64,
    /// The lens of a perspective view, as a 35 mm camera's focal length in millimetres
    /// (LENSLENGTH): a longer lens sees less and flattens depth, a shorter one sees more.
    pub lens: f64,
}

/// A perspective view's eye: its place, its distance from the focal plane and its depth.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub eye: Vec3,
    /// From the eye to the focal plane.
    pub distance: f64,
    /// The eye's depth along the view direction.
    pub depth: f64,
}

/// The lens a view starts with, in millimetres (a 35 mm camera's standard lens, AutoCAD's
/// LENSLENGTH default).
pub const LENS: f64 = 50.0;
/// The shortest and longest lens a view takes, in millimetres.
pub const MIN_LENS: f64 = 4.0;
pub const MAX_LENS: f64 = 2000.0;
/// The height of a 35 mm camera's frame (36 × 24 mm): a lens of this length sees the focal
/// plane's height from as far away as it is high.
const FRAME: f64 = 24.0;
/// What is nearer the eye than this fraction of its distance to the focal plane is not drawn.
pub const NEAR: f64 = 0.05;

/// The steepest a view can look (degrees from the XY plane), so up stays defined.
const MAX_ELEVATION: f64 = 90.0;

impl View3d {
    /// A view looking along `dir`; `None` for a direction that is no direction.
    /// `self` with the way it is seen (up, perspective, focus) taken from `base`: for the views
    /// panning, zooming and framing make from one.
    pub fn like(self, base: &View3d) -> View3d {
        View3d { perspective: base.perspective, focus: base.focus, lens: base.lens, ..self.with_up(base.up) }
    }

    /// The view as a drawing file keeps it (a VPORT record): looking at the point in the middle
    /// of the screen (at the focal plane's depth), its direction as long as a perspective
    /// camera's distance, its screen up as the twist of the display coordinates.
    pub fn saved(&self) -> TileView3d {
        let (x, y) = self.axes();
        let target = x * self.center.x + y * self.center.y + self.dir * self.focus;
        let n = -self.dir;
        let m = Mat4::ocs(n);
        let (ax, ay) = (m.apply_vec(Vec3::X), m.apply_vec(Vec3::Y));
        let twist = y.dot(ax).atan2(y.dot(ay));
        let distance = self.camera().map_or(1.0, |c| c.distance);
        let distance = if distance.is_finite() && distance > 0.0 { distance } else { 1.0 };
        TileView3d {
            direction: n * distance,
            target: if target.is_finite() { target } else { Vec3::ZERO },
            center: Vec2::ZERO,
            height: self.height,
            twist: if twist.is_finite() { draftcraft_geom::norm_angle(twist) } else { 0.0 },
            lens: self.lens_or_default(),
            perspective: self.perspective,
            style: self.style,
        }
    }

    /// The view a drawing file keeps ([`View3d::saved`]); `None` for values that make no view.
    pub fn from_saved(t: &TileView3d) -> Option<View3d> {
        if !t.usable() {
            return None;
        }
        let n = t.direction.normalized();
        let m = Mat4::ocs(n);
        let (ax, ay) = (m.apply_vec(Vec3::X), m.apply_vec(Vec3::Y));
        let up = ax * t.twist.sin() + ay * t.twist.cos();
        // The display centre turned back by the twist, from the target.
        let c = t.center.rotate(-t.twist);
        let p = t.target + ax * c.x + ay * c.y;
        // Up is the drawing's Z where that shows the same screen (the usual view), so orbiting
        // turns about Z as before.
        let v = View3d::new(-n, Vec2::ZERO, t.height, t.style)?;
        let v = if (v.axes().1 - up).len() < 1e-9 { v } else { v.with_up(up) };
        let (x, y) = v.axes();
        let center = Vec2::new(p.dot(x), p.dot(y));
        let focus = p.dot(v.dir);
        let lens = if t.lens > 0.0 { t.lens.clamp(MIN_LENS, MAX_LENS) } else { LENS };
        (center.is_finite() && focus.is_finite()).then_some(View3d { center, focus, lens, perspective: t.perspective, ..v })
    }

    /// The perspective eye, or `None` for a parallel view.
    pub fn camera(&self) -> Option<Camera> {
        if !self.perspective {
            return None;
        }
        let (x, y) = self.axes();
        let distance = self.height * self.lens_or_default() / FRAME;
        let depth = self.focus - distance;
        Some(Camera { eye: x * self.center.x + y * self.center.y + self.dir * depth, distance, depth })
    }

    /// Where drawing point `p` is seen on the view plane, as the screen shows it (in perspective,
    /// a point nearer the eye is farther from the centre), and its depth; `None` for a point at or
    /// behind the eye.
    pub fn project(&self, p: Vec3) -> Option<(Vec2, f64)> {
        let (q, z) = self.to_plane(p);
        let Some(c) = self.camera() else { return Some((q, z)) };
        let dz = z - c.depth;
        if dz <= c.distance * NEAR {
            return None;
        }
        Some((self.center + (q - self.center) * (c.distance / dz), z))
    }

    /// The line of sight through view-plane point `q` (as the screen shows it): its origin and
    /// unit direction.
    pub fn ray(&self, q: Vec2) -> (Vec3, Vec3) {
        let (x, y) = self.axes();
        match self.camera() {
            Some(c) => (c.eye, (self.dir * c.distance + x * (q.x - self.center.x) + y * (q.y - self.center.y)).normalized()),
            None => (x * q.x + y * q.y, self.dir),
        }
    }

    /// The lens in millimetres, kept within what a view takes.
    pub fn lens_or_default(&self) -> f64 {
        if self.lens.is_finite() && self.lens > 0.0 { self.lens.clamp(MIN_LENS, MAX_LENS) } else { LENS }
    }

    /// The same view through a lens of `mm` millimetres (kept within [`MIN_LENS`] and
    /// [`MAX_LENS`]); `None` for a length that is no length. The focal plane keeps what it
    /// shows, so the model's middle stays the same size and what is nearer or farther changes.
    pub fn with_lens(self, mm: f64) -> Option<View3d> {
        (mm.is_finite() && mm > 0.0).then(|| View3d { lens: mm.clamp(MIN_LENS, MAX_LENS), ..self })
    }

    /// The same view in perspective (or parallel), focused on the middle of the drawing's
    /// model space.
    pub fn with_perspective(self, on: bool, d: &Drawing) -> View3d {
        let focus = self.model_depth(d).unwrap_or(self.focus);
        View3d { perspective: on, focus, ..self }
    }

    /// The depth (along `dir`) of the middle of model space; `None` for an empty one.
    pub fn model_depth(&self, d: &Drawing) -> Option<f64> {
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        let mut add = |p: Vec3| {
            let z = p.dot(self.dir);
            if z.is_finite() {
                lo = lo.min(z);
                hi = hi.max(z);
            }
        };
        for e in d.space(&Space::Model)?.iter() {
            match &e.kind {
                EntityKind::Solid3d(so) => so.look.positions.iter().for_each(|p| add(so.world(*p))),
                _ => {
                    let b = draftcraft_doc::extent_bounds(d, e);
                    if b.min.is_finite() && b.max.is_finite() && b.min.x <= b.max.x {
                        b.corners().iter().for_each(|c| add(c.to3(0.0)));
                    }
                }
            }
        }
        (lo <= hi).then_some((lo + hi) * 0.5)
    }

    /// The same view with screen up made from `up` (when it is no direction along the view).
    pub fn with_up(self, up: Vec3) -> View3d {
        let u = up.normalized();
        if u.is_finite() && u.len() > 0.5 { View3d { up: u, ..self } } else { self }
    }

    pub fn new(dir: Vec3, center: Vec2, height: f64, style: VisualStyle) -> Option<View3d> {
        let d = dir.normalized();
        let usable = d.is_finite() && d.len() > 0.5 && center.is_finite() && height.is_finite() && height > 1e-12;
        usable.then_some(View3d { dir: d, center, height, style, up: Vec3::Z, perspective: false, focus: 0.0, lens: LENS })
    }

    /// The view plane's axes in the drawing: screen right and screen up. Up is the drawing's Z
    /// as the viewer sees it; looking straight down (or up) it is the drawing's Y, so the top
    /// view is the plan view.
    pub fn axes(&self) -> (Vec3, Vec3) {
        let d = self.dir;
        let mut up = self.up - d * d.dot(self.up);
        if up.len() < 1e-9 {
            up = Vec3::Z - d * d.dot(Vec3::Z);
        }
        if up.len() < 1e-9 {
            up = Vec3::Y;
        }
        let x = d.cross(up).normalized();
        let y = x.cross(d).normalized();
        (x, y)
    }

    /// Where drawing point `p` is on the view plane, and how far along the view direction it
    /// is (larger is farther from the viewer).
    pub fn to_plane(&self, p: Vec3) -> (Vec2, f64) {
        let (x, y) = self.axes();
        (Vec2::new(p.dot(x), p.dot(y)), p.dot(self.dir))
    }

    /// The point of the drawing's XY plane seen at view-plane point `q`; `None` when the view
    /// looks along that plane (front, side views).
    pub fn on_xy(&self, q: Vec2) -> Option<Vec2> {
        self.on_plane(q, Vec3::ZERO, Vec3::Z).map(|w| w.xy())
    }

    /// The point of the plane through `origin` with `normal` seen at view-plane point `q`;
    /// `None` when the line of sight runs along that plane (or away from it).
    pub fn on_plane(&self, q: Vec2, origin: Vec3, normal: Vec3) -> Option<Vec3> {
        let (o, d) = self.ray(q);
        let n = normal.normalized();
        let dn = d.dot(n);
        if dn.is_nan() || dn.abs() < 1e-6 {
            return None;
        }
        let t = (origin - o).dot(n) / dn;
        let w = o + d * t;
        (w.is_finite() && (!self.perspective || t > 0.0)).then_some(w)
    }

    /// The viewer's compass direction (degrees in XY from the X axis, toward the viewer) and
    /// elevation (degrees above the XY plane).
    pub fn angles(&self) -> (f64, f64) {
        let v = -self.dir;
        let el = v.z.clamp(-1.0, 1.0).asin().to_degrees();
        // Straight down or up: the plan view, seen from the south.
        let az = if v.x.hypot(v.y) < 1e-9 { -90.0 } else { v.y.atan2(v.x).to_degrees() };
        (az, el)
    }

    /// This view turned about the drawing's Z axis by `azimuth` degrees and tilted by
    /// `elevation` degrees (3DORBIT), keeping the framing. The elevation stops at straight
    /// down and straight up.
    pub fn orbited(&self, azimuth: f64, elevation: f64) -> Option<View3d> {
        if !(azimuth.is_finite() && elevation.is_finite()) {
            return None;
        }
        let (az, el) = self.angles();
        let az = (az + azimuth).to_radians();
        let el = (el + elevation).clamp(-MAX_ELEVATION, MAX_ELEVATION).to_radians();
        let v = Vec3::new(el.cos() * az.cos(), el.cos() * az.sin(), el.sin());
        // Keep the orbit's compass direction at the poles: a view straight down is seen from
        // that direction's side by `axes` only when it is not exactly vertical.
        let v = if el.cos() < 1e-9 { Vec3::new(1e-7 * az.cos(), 1e-7 * az.sin(), el.sin()) } else { v };
        View3d::new(-v, self.center, self.height, self.style).map(|v| View3d {
            perspective: self.perspective,
            focus: self.focus,
            lens: self.lens,
            ..v
        })
    }

    /// This view turned freely (3DFORBIT): by `yaw` degrees about screen up and `pitch` degrees
    /// about screen right, with no stop at the poles: the model can be turned over, and screen up
    /// goes with it (`up`).
    pub fn free_orbited(&self, yaw: f64, pitch: f64) -> Option<View3d> {
        if !(yaw.is_finite() && pitch.is_finite()) {
            return None;
        }
        let (x, y) = self.axes();
        let turn = |v: Vec3, axis: Vec3, a: f64| v * a.cos() + axis.cross(v) * a.sin() + axis * (axis.dot(v) * (1.0 - a.cos()));
        let (yaw, pitch) = (yaw.to_radians(), pitch.to_radians());
        let (d, u) = (turn(self.dir, y, yaw), turn(y, y, yaw));
        // The right axis turned with the yaw, too.
        let x = turn(x, y, yaw);
        let (d, u) = (turn(d, x, pitch), turn(u, x, pitch));
        let v = View3d::new(d, self.center, self.height, self.style)?.with_up(u);
        Some(View3d { perspective: self.perspective, focus: self.focus, lens: self.lens, ..v })
    }

    /// [`View3d::free_orbited`] about the drawing point `pivot`, which stays where it is on screen.
    pub fn free_orbited_about(&self, yaw: f64, pitch: f64, pivot: Vec3) -> Option<View3d> {
        let o = self.free_orbited(yaw, pitch)?;
        if !pivot.is_finite() {
            return Some(o);
        }
        let offset = self.to_plane(pivot).0 - self.center;
        Some(View3d { center: o.to_plane(pivot).0 - offset, focus: o.dir.dot(pivot), ..o })
    }

    /// Like [`View3d::orbited`], but the drawing point `pivot` stays where it is on screen, so
    /// the model turns about it instead of about the drawing's origin.
    pub fn orbited_about(&self, azimuth: f64, elevation: f64, pivot: Vec3) -> Option<View3d> {
        let o = self.orbited(azimuth, elevation)?;
        if !pivot.is_finite() {
            return Some(o);
        }
        let offset = self.to_plane(pivot).0 - self.center;
        View3d::new(o.dir, o.to_plane(pivot).0 - offset, o.height, o.style).map(|v| View3d {
            perspective: o.perspective,
            focus: o.dir.dot(pivot),
            lens: o.lens,
            ..v
        })
    }

    /// The view moved by `by` (view-plane units): panning.
    pub fn panned(&self, by: Vec2) -> Option<View3d> {
        View3d::new(self.dir, self.center + by, self.height, self.style).map(|v| v.like(self))
    }

    /// The view zoomed by `factor` (above 1 shows less) about view-plane point `at`.
    pub fn zoomed(&self, factor: f64, at: Vec2) -> Option<View3d> {
        if !(factor.is_finite() && factor > 0.0) {
            return None;
        }
        let height = self.height / factor;
        let center = at + (self.center - at) * (1.0 / factor);
        View3d::new(self.dir, center, height, self.style).map(|v| v.like(self))
    }

    /// This view framed around the drawing's model space (with a margin), or kept when there
    /// is nothing to frame.
    pub fn fitted(&self, d: &Drawing, aspect: f64) -> View3d {
        let mut min = Vec2::new(f64::INFINITY, f64::INFINITY);
        let mut max = Vec2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        each_model_point(d, &mut |p| {
            let (q, _) = self.to_plane(p);
            if q.is_finite() {
                min = Vec2::new(min.x.min(q.x), min.y.min(q.y));
                max = Vec2::new(max.x.max(q.x), max.y.max(q.y));
            }
        });
        if !(min.x <= max.x && min.y <= max.y) {
            return *self;
        }
        let aspect = if aspect.is_finite() && aspect > 1e-6 { aspect } else { 1.0 };
        let w = (max.x - min.x).max(1e-9);
        let h = (max.y - min.y).max(1e-9);
        let height = h.max(w / aspect) * 1.1;
        let framed = View3d::new(self.dir, (min + max) * 0.5, height, self.style).map_or(*self, |v| v.like(self));
        if !self.perspective {
            return View3d { focus: self.focus, ..framed };
        }
        // A perspective view is focused on the middle of what it frames, and what is nearer the
        // eye than that looks bigger: find the smallest view that holds all of it. Moving the eye
        // back (a taller view) shrinks the near parts toward their parallel size, so whether a
        // height fits only changes once: bisect for it, recentring on what is seen between rounds.
        let mut v = View3d { focus: self.model_depth(d).unwrap_or(self.focus), ..framed };
        // What the view sees of the model on its plane: the box round it, `None` when some of it
        // is behind the eye or too near it.
        let seen = |w: &View3d| -> Option<(Vec2, Vec2)> {
            let mut lo = Vec2::new(f64::INFINITY, f64::INFINITY);
            let mut hi = Vec2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
            let mut all = true;
            each_model_point(d, &mut |p| match w.project(p) {
                Some((q, _)) if q.is_finite() => {
                    lo = Vec2::new(lo.x.min(q.x), lo.y.min(q.y));
                    hi = Vec2::new(hi.x.max(q.x), hi.y.max(q.y));
                }
                _ => all = false,
            });
            (all && lo.x <= hi.x && lo.y <= hi.y).then_some((lo, hi))
        };
        let fits = |w: &View3d| {
            seen(w).is_some_and(|(lo, hi)| {
                let half = Vec2::new(w.height * aspect / 2.0, w.height / 2.0) * (1.0 / 1.1);
                (lo.x - w.center.x).abs().max((hi.x - w.center.x).abs()) <= half.x
                    && (lo.y - w.center.y).abs().max((hi.y - w.center.y).abs()) <= half.y
            })
        };
        for round in 0..4 {
            if round > 0
                && let Some((lo, hi)) = seen(&v)
            {
                v.center = (lo + hi) * 0.5;
            }
            let base = v;
            let tall = |h: f64| View3d { height: h, ..base };
            let mut hi = v.height.max(1e-9);
            let mut n = 0;
            while !fits(&tall(hi)) && n < 64 {
                hi *= 2.0;
                n += 1;
            }
            let mut lo = hi;
            n = 0;
            while fits(&tall(lo)) && n < 64 {
                hi = lo;
                lo /= 2.0;
                n += 1;
            }
            for _ in 0..40 {
                let mid = (lo + hi) * 0.5;
                if fits(&tall(mid)) {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            v.height = hi;
        }
        v
    }
}

/// Whether a plane with this normal stands at an angle to the XY plane, so that what is drawn on
/// it (a block reference, a dimension) is kept in the plane's own coordinates and stands there in
/// 3D. A level plane is not tilted, nor one that is no direction. Neither is an upside-down one:
/// the DXF and DWG readers take a block reference whose normal is within 1e-3 of -Z (its x and y
/// at most 1e-3 of its z) as mirrored, and turn it into the geometry it draws (the mirrored
/// point, a negative X scale) while keeping the normal as read, so this follows the same rule.
pub fn tilted(normal: Vec3) -> bool {
    let n = normal.normalized();
    let side = n.x.hypot(n.y);
    n.is_finite() && side > 1e-9 && !(n.z < 0.0 && side <= 1e-3 * n.z.abs())
}

/// Every point that bounds the drawing's model space: a solid's mesh corners, and the corners
/// of every other object's extents (on its plane). Hidden objects and frozen layers don't count, as
/// in the plan view's extents.
fn each_model_point(d: &Drawing, f: &mut impl FnMut(Vec3)) {
    let Some(st) = d.space(&Space::Model) else { return };
    for e in st.iter().filter(|e| d.in_extents(e)) {
        each_point(d, e, f);
    }
}

/// The points that bound one object where the 3D view draws it: a solid's mesh corners, its own
/// edges and faces for an object off the XY plane (drawn on a tilted UCS, say), and the corners
/// of its plan extents at its height for the others.
fn each_point(d: &Drawing, e: &draftcraft_doc::Entity, f: &mut impl FnMut(Vec3)) {
    match &e.kind {
        EntityKind::Solid3d(so) => so.look.positions.iter().for_each(|p| f(so.world(*p))),
        _ => {
            let z = match draftcraft_render::wire3d::placement(e) {
                Placement::Spatial(w) => {
                    w.lines.iter().flatten().chain(w.faces.iter().flatten()).for_each(|p| f(*p));
                    return;
                }
                Placement::Lifted(z) => z,
                Placement::Flat => 0.0,
            };
            // A dimension or a block reference on a tilted plane has its extents in that
            // plane's coordinates, and stands there.
            let n = e.common.extrusion.normalized();
            let stands = tilted(n);
            let height = match &e.kind {
                EntityKind::Dimension(dim) if stands => Some(dim.defpt.dot(n)),
                EntityKind::Insert(ins) if stands => Some(ins.insert.z),
                _ => None,
            };
            let b = draftcraft_doc::extent_bounds(d, e);
            if b.min.is_finite() && b.max.is_finite() && b.min.x <= b.max.x {
                match height {
                    Some(up) => b.corners().iter().for_each(|c| f(Mat4::ocs(n).apply(c.to3(up)))),
                    None => b.corners().iter().for_each(|c| f(c.to3(z))),
                }
            }
        }
    }
}

impl crate::Session {
    /// The 3D view of the current drawing's model space; `None` in the plan view, in a layout
    /// and inside a layout viewport.
    pub fn view3d(&self) -> Option<View3d> {
        let st = self.state().ok()?;
        if st.space != Space::Model || st.block_edit.is_some() {
            return None;
        }
        st.view3d
    }
    /// The plan view seen as a top 3D view with the same framing: what the ViewCube turns when
    /// it is dragged in the plan view, and the view it starts from. `None` where no 3D view can
    /// be shown (a layout, a layout viewport, the block editor), as VPOINT refuses there.
    pub fn plan_as_view3d(&self) -> Option<View3d> {
        let st = self.state().ok()?;
        if st.space != Space::Model || st.mspace.is_some() || st.block_edit.is_some() {
            return None;
        }
        let pv = st.view();
        View3d::new(Vec3::new(0.0, 0.0, -1.0), pv.center, pv.height, VisualStyle::Wireframe)
    }
    /// The middle of the box round the model-space objects `hs` in space (where the 3D view
    /// draws them): where the move, rotate and scale gizmos sit. `None` when none of them is in
    /// model space or none has extents.
    pub fn middle3d(&self, hs: &[draftcraft_doc::Handle]) -> Option<Vec3> {
        let d = self.doc().ok()?;
        let st = d.space(&Space::Model)?;
        let mut lo = Vec3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
        let mut hi = Vec3::new(f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        for h in hs {
            let Some(e) = st.get(*h) else { continue };
            each_point(d, e, &mut |p| {
                if p.x.is_finite() && p.y.is_finite() && p.z.is_finite() {
                    lo = Vec3::new(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z));
                    hi = Vec3::new(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z));
                }
            });
        }
        (lo.x <= hi.x && lo.y <= hi.y && lo.z <= hi.z).then(|| (lo + hi) * 0.5)
    }
    /// Show model space in `v` (`None`: back to the plan view). Navigation, not an edit: no undo.
    pub fn set_view3d(&mut self, v: Option<View3d>) {
        if let Ok(st) = self.state_mut() {
            st.view3d = v;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Vec2, b: Vec2) -> bool {
        (a - b).len() < 1e-9
    }

    #[test]
    fn a_view_comes_back_from_the_form_a_file_keeps() {
        let base = View3d::new(Vec3::new(-1.0, 2.0, -0.5), Vec2::new(3.0, -4.0), 25.0, VisualStyle::XRay).unwrap();
        // Up the drawing's Z (the usual), a turned up (the plan view of a tilted UCS), in perspective.
        let turned = base.with_up(Vec3::new(1.0, 0.3, 0.2));
        let far = View3d { perspective: true, focus: 7.5, lens: 85.0, ..base };
        for v in [base, turned, far] {
            let back = View3d::from_saved(&v.saved()).unwrap();
            assert!((back.dir - v.dir).len() < 1e-12, "{back:?} vs {v:?}");
            assert!(close(back.center, v.center), "{back:?} vs {v:?}");
            assert!((back.axes().0 - v.axes().0).len() < 1e-9 && (back.axes().1 - v.axes().1).len() < 1e-9);
            assert_eq!((back.style, back.perspective, back.height), (v.style, v.perspective, v.height));
            assert!(!v.perspective || ((back.focus - v.focus).abs() < 1e-9 && (back.lens - v.lens).abs() < 1e-12));
        }
        // Up stays the drawing's Z where it shows the same screen, so orbiting turns about Z.
        assert_eq!(View3d::from_saved(&base.saved()).unwrap().up, Vec3::Z);
        // Values that make no view.
        let bad = TileView3d { height: f64::NAN, ..base.saved() };
        assert!(View3d::from_saved(&bad).is_none());
        let bad = TileView3d { direction: Vec3::ZERO, ..base.saved() };
        assert!(View3d::from_saved(&bad).is_none());
    }

    #[test]
    fn a_perspective_view_sees_near_things_bigger_and_its_rays_go_back_through_them() {
        let v = View3d::new(Vec3::new(-1.0, 1.0, -1.0), Vec2::ZERO, 10.0, VisualStyle::Wireframe).unwrap();
        let p = Vec3::new(1.0, 2.0, 3.0);
        let par = v.project(p).unwrap().0;
        let pv = View3d { perspective: true, focus: v.dir.dot(Vec3::ZERO), ..v };
        let per = pv.project(p).unwrap().0;
        // The focal plane (through the origin) is unscaled; a point toward the eye is bigger.
        let near = p - pv.dir * 5.0;
        let ratio = pv.project(near).unwrap().0.len() / pv.to_plane(near).0.len();
        assert!(ratio > 1.0, "{ratio}");
        assert!((pv.project(Vec3::ZERO).unwrap().0 - Vec2::ZERO).len() < 1e-12);
        assert!((per - par).len() > 1e-6 || p.dot(pv.dir).abs() < 1e-9);
        // The ray through where a point is seen passes through the point.
        let (o, d) = pv.ray(per);
        let t = (p - o).dot(d);
        assert!(((o + d * t) - p).len() < 1e-9, "{:?}", (o + d * t) - p);
        // Parallel rays also, of course.
        let (o, d) = v.ray(par);
        assert!(((o + d * (p - o).dot(d)) - p).len() < 1e-9);
        // Behind the eye nothing is seen.
        assert!(pv.project(p - pv.dir * 100.0).is_none());
        // Panning, zooming and orbiting keep the perspective; orbiting about a point refocuses.
        assert!(pv.panned(Vec2::new(1.0, 1.0)).unwrap().perspective && pv.zoomed(2.0, Vec2::ZERO).unwrap().perspective);
        assert!(pv.orbited(10.0, 5.0).unwrap().perspective && pv.free_orbited(10.0, 5.0).unwrap().perspective);
        let o = pv.orbited_about(30.0, 10.0, p).unwrap();
        assert!((o.focus - o.dir.dot(p)).abs() < 1e-9);
    }

    #[test]
    /// ZOOM Extents in perspective: the near corners look bigger than in a parallel view, so the
    /// framing widens until every corner is in the window.
    fn a_perspective_view_fits_the_whole_model() {
        use draftcraft_doc::{Common, Line};
        let mut d = Drawing::new_metric();
        let l = |a: (f64, f64), b: (f64, f64)| EntityKind::Line(Line { a: Vec3::new(a.0, a.1, 0.0), b: Vec3::new(b.0, b.1, 0.0) });
        for (a, b) in [((0.0, 0.0), (100.0, 0.0)), ((100.0, 0.0), (100.0, 60.0)), ((100.0, 60.0), (0.0, 60.0)), ((0.0, 60.0), (0.0, 0.0))] {
            d.add(&Space::Model, Common::default(), l(a, b)).unwrap();
        }
        let aspect = 1.6;
        let v = View3d::new(Vec3::new(-1.0, 1.3, -0.8), Vec2::ZERO, 10.0, VisualStyle::Wireframe).unwrap();
        for lens in [12.0, 20.0, 50.0, 200.0] {
            let pv = v.with_perspective(true, &d).with_lens(lens).unwrap().fitted(&d, aspect);
            assert!(pv.perspective && pv.lens == lens);
            let (hh, hw) = (pv.height / 2.0, pv.height * aspect / 2.0);
            for c in [(0.0, 0.0), (100.0, 0.0), (100.0, 60.0), (0.0, 60.0)] {
                let (q, _) = pv.project(Vec3::new(c.0, c.1, 0.0)).expect("in front of the eye");
                let o = q - pv.center;
                assert!(o.x.abs() <= hw + 1e-6 && o.y.abs() <= hh + 1e-6, "{c:?} is seen at {o:?}, outside {hw} by {hh}");
            }
            // And it is a fit, not a view from far away: some corner is near the edge.
            let most = [(0.0, 0.0), (100.0, 0.0), (100.0, 60.0), (0.0, 60.0)]
                .iter()
                .filter_map(|c| pv.project(Vec3::new(c.0, c.1, 0.0)))
                .map(|(q, _)| ((q.x - pv.center.x).abs() / hw).max((q.y - pv.center.y).abs() / hh))
                .fold(0.0, f64::max);
            assert!(most > 0.8, "{lens} mm: {most}");
        }
    }

    #[test]
    /// A longer lens puts the eye farther back: the focal plane keeps its size, and a point
    /// toward the eye is enlarged less. Lengths out of range are kept in it; none is refused.
    fn a_longer_lens_flattens_the_perspective() {
        let v = View3d::new(Vec3::new(-1.0, 1.0, -1.0), Vec2::ZERO, 10.0, VisualStyle::Wireframe).unwrap();
        let pv = View3d { perspective: true, focus: 0.0, ..v };
        assert_eq!(pv.lens, LENS);
        let near = Vec3::new(1.0, 2.0, 0.0) - pv.dir * 6.0;
        let grow = |w: &View3d| w.project(near).unwrap().0.len() / w.to_plane(near).0.len();
        let wide = pv.with_lens(20.0).unwrap();
        let tele = pv.with_lens(200.0).unwrap();
        assert!(grow(&wide) > grow(&pv) && grow(&pv) > grow(&tele) && grow(&tele) > 1.0, "{} {} {}", grow(&wide), grow(&pv), grow(&tele));
        // The focal plane is the same size through any lens.
        let on_focus = Vec3::new(3.0, 0.0, 0.0) - pv.dir * pv.dir.dot(Vec3::new(3.0, 0.0, 0.0));
        assert!((wide.project(on_focus).unwrap().0 - tele.project(on_focus).unwrap().0).len() < 1e-9);
        // The camera stands lens / 24 heights away.
        assert!((pv.camera().unwrap().distance - 10.0 * 50.0 / 24.0).abs() < 1e-9);
        assert_eq!(pv.with_lens(1.0).unwrap().lens, MIN_LENS);
        assert_eq!(pv.with_lens(1e9).unwrap().lens, MAX_LENS);
        assert!(pv.with_lens(f64::NAN).is_none() && pv.with_lens(-5.0).is_none());
        // Panning, zooming and orbiting keep the lens.
        assert_eq!(tele.panned(Vec2::new(1.0, 0.0)).unwrap().lens, 200.0);
        assert_eq!(tele.zoomed(2.0, Vec2::ZERO).unwrap().lens, 200.0);
        assert_eq!(tele.orbited_about(10.0, 5.0, Vec3::ZERO).unwrap().lens, 200.0);
        assert_eq!(tele.free_orbited(10.0, 5.0).unwrap().lens, 200.0);
    }

    #[test]
    fn a_free_orbit_matches_the_constrained_one_and_can_turn_over() {
        let v = View3d::new(Vec3::new(-1.0, 1.0, 0.0), Vec2::ZERO, 20.0, VisualStyle::Wireframe).unwrap();
        // Level, screen up is the drawing's Z, so a free turn is a constrained orbit: yaw about Z,
        // pitch about the screen's right.
        let free = v.free_orbited(15.0, 0.0).unwrap();
        let con = v.orbited(15.0, 0.0).unwrap();
        assert!((free.dir - con.dir).len() < 1e-9, "{:?} {:?}", free.dir, con.dir);
        let free = v.free_orbited(0.0, 20.0).unwrap();
        let con = v.orbited(0.0, -20.0).unwrap();
        assert!((free.dir - con.dir).len() < 1e-9, "{:?} {:?}", free.dir, con.dir);
        // Past the pole the view keeps turning and ends upside down: Z points down the screen.
        let over = v.free_orbited(0.0, 200.0).unwrap();
        let (_, up) = over.axes();
        assert!(up.z < 0.0, "{up:?}");
        // Turning back gives the original view.
        let back = over.free_orbited(0.0, -200.0).unwrap();
        assert!((back.dir - v.dir).len() < 1e-9 && (back.axes().1 - v.axes().1).len() < 1e-9);
        assert!(v.free_orbited(f64::NAN, 0.0).is_none());
        // Panning and zooming keep a turned-over view turned over.
        assert!((over.panned(Vec2::new(1.0, 2.0)).unwrap().axes().1 - over.axes().1).len() < 1e-9);
        assert!((over.zoomed(2.0, Vec2::ZERO).unwrap().axes().1 - over.axes().1).len() < 1e-9);
    }

    #[test]
    fn a_view_point_lands_on_a_tilted_plane() {
        let v = View3d::new(Vec3::new(-1.0, 1.0, -1.0), Vec2::ZERO, 20.0, VisualStyle::Hidden).unwrap();
        // The plane x = 3: a view-plane point's ray meets it at x = 3.
        let w = v.on_plane(Vec2::new(1.0, 2.0), Vec3::new(3.0, 0.0, 0.0), Vec3::X).unwrap();
        assert!((w.x - 3.0).abs() < 1e-9);
        assert!((v.to_plane(w).0 - Vec2::new(1.0, 2.0)).len() < 1e-9);
        // A view along the plane has no point on it.
        let side = View3d::new(Vec3::X, Vec2::ZERO, 20.0, VisualStyle::Hidden).unwrap();
        assert!(side.on_plane(Vec2::ZERO, Vec3::ZERO, Vec3::Y).is_none());
    }

    #[test]
    fn orbiting_about_a_point_keeps_it_where_it_is_on_screen() {
        let v = View3d::new(Vec3::new(-1.0, 1.0, -1.0), Vec2::new(5000.0, 3000.0), 20.0, VisualStyle::Hidden).unwrap();
        let pivot = Vec3::new(5000.0, 4000.0, 10.0);
        let before = v.to_plane(pivot).0 - v.center;
        let o = v.orbited_about(37.0, -12.0, pivot).unwrap();
        let after = o.to_plane(pivot).0 - o.center;
        assert!(close(before, after), "{before:?} {after:?}");
        // The plain orbit swings a model far from the origin out of the view; this one does not.
        assert!(o.dir != v.dir);
        assert!(v.orbited_about(1.0, 1.0, Vec3::new(f64::NAN, 0.0, 0.0)).is_some());
    }

    #[test]
    fn the_top_view_is_the_plan_view() {
        let v = View3d::new(Vec3::new(0.0, 0.0, -1.0), Vec2::ZERO, 10.0, VisualStyle::Hidden).unwrap();
        let (q, _) = v.to_plane(Vec3::new(3.0, 4.0, 7.0));
        assert!(close(q, Vec2::new(3.0, 4.0)), "{q:?}");
        assert!(close(v.on_xy(Vec2::new(3.0, 4.0)).unwrap(), Vec2::new(3.0, 4.0)));
    }

    #[test]
    fn an_iso_view_finds_the_xy_point_under_the_cursor() {
        let v = View3d::new(Vec3::new(-1.0, 1.0, -1.0), Vec2::ZERO, 10.0, VisualStyle::Shaded).unwrap();
        let p = Vec2::new(2.0, -5.0);
        let (q, _) = v.to_plane(p.to3(0.0));
        assert!(close(v.on_xy(q).unwrap(), p));
        // Z points up on screen.
        let (_, up) = v.axes();
        assert!(up.z > 0.5, "{up:?}");
        // Looking along the XY plane there is no point to find.
        let front = View3d::new(Vec3::Y, Vec2::ZERO, 10.0, VisualStyle::Shaded).unwrap();
        assert!(front.on_xy(Vec2::new(1.0, 1.0)).is_none());
    }

    #[test]
    fn orbiting_turns_and_tilts_and_stops_at_the_pole() {
        let top = View3d::new(Vec3::new(0.0, 0.0, -1.0), Vec2::ZERO, 10.0, VisualStyle::Wireframe).unwrap();
        let (az, el) = top.angles();
        assert!((az + 90.0).abs() < 1e-9 && (el - 90.0).abs() < 1e-9);
        let tilted = top.orbited(0.0, -45.0).unwrap();
        let (az, el) = tilted.angles();
        assert!((az + 90.0).abs() < 1e-6 && (el - 45.0).abs() < 1e-6, "{az} {el}");
        // Tilting from the south keeps Y pointing away on screen.
        let (_, up) = tilted.axes();
        assert!(up.y > 0.0 && up.z > 0.0, "{up:?}");
        let over = tilted.orbited(30.0, 500.0).unwrap();
        assert!((over.angles().1 - 90.0).abs() < 1e-3);
        assert!(top.orbited(f64::NAN, 0.0).is_none());
        assert!(View3d::new(Vec3::ZERO, Vec2::ZERO, 1.0, VisualStyle::Hidden).is_none());
    }

    #[test]
    fn the_plan_view_is_a_top_view_with_its_framing_and_a_drag_turns_it() {
        let s = crate::Session::new();
        let v = s.plan_as_view3d().unwrap();
        let pv = s.state().unwrap().view();
        assert!((v.dir - Vec3::new(0.0, 0.0, -1.0)).len() < 1e-12, "{:?}", v.dir);
        assert!(close(v.center, pv.center) && (v.height - pv.height).abs() < 1e-12);
        // Turned from the plan view (a ViewCube drag), the view tilts away from the top.
        let tilted = v.orbited(0.0, -30.0).unwrap();
        assert!((tilted.angles().1 - 60.0).abs() < 1e-6, "{:?}", tilted.angles());
    }

    #[test]
    fn zoom_keeps_the_point_under_the_cursor() {
        let v = View3d::new(Vec3::new(0.0, 0.0, -1.0), Vec2::new(5.0, 5.0), 10.0, VisualStyle::Hidden).unwrap();
        let at = Vec2::new(8.0, 2.0);
        let z = v.zoomed(2.0, at).unwrap();
        assert!((z.height - 5.0).abs() < 1e-12);
        // `at` sits at the same fraction of the screen.
        assert!(close((at - v.center) * (1.0 / v.height), (at - z.center) * (1.0 / z.height)));
        assert!(v.zoomed(0.0, at).is_none());
    }

    #[test]
    fn style_names_parse_like_vscurrent_options() {
        assert_eq!(VisualStyle::parse("Shaded with edges"), Some(VisualStyle::ShadedWithEdges));
        assert_eq!(VisualStyle::parse("3D Wireframe"), Some(VisualStyle::Wireframe));
        assert_eq!(VisualStyle::parse("X-Ray"), Some(VisualStyle::XRay));
        assert_eq!(VisualStyle::parse("nope"), None);
        for n in VisualStyle::names() {
            assert_eq!(VisualStyle::parse(n).map(VisualStyle::name), Some(n));
        }
    }
}
