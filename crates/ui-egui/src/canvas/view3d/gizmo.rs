//! The gizmos of the 3D view (DEFAULTGIZMO), as AutoCAD shows them on objects selected in a 3D
//! visual style: with objects selected and no command running, the move, rotate or scale gizmo
//! sits in their middle, lined up with the UCS.
//!
//! - Move: an arrow along each axis, a square for each plane between two of them, and the
//!   middle (the view plane). Drag one, or click it, move the pointer and click again.
//! - Rotate: a ring about each axis; the angle goes by whole degrees and keeps to multiples of
//!   15° near them.
//! - Scale: every part scales the objects alike from the middle.
//!
//! While a part is dragged the objects' edges show where they go; letting go (or the second
//! click) runs 3DMOVE, 3DROTATE or 3DSCALE in their JSON forms, so the change is one undo step
//! and the objects stay selected. Escape puts the gizmo down without a change.

use std::collections::HashSet;

use draftcraft_doc::Handle;
use draftcraft_geom::{Mat4, Vec3};
use egui::{Color32, Pos2, Rect, Shape, Stroke, vec2};
use serde_json::json;

use super::{Proj, Scene};
use crate::CadApp;

/// How long the gizmo's axes are on screen, in points.
const SIZE: f32 = 80.0;
/// How near the pointer must come to a part to take it, in points.
const REACH: f32 = 7.0;
/// Less pointer movement than this between pressing and letting go is a click: the part then
/// follows the pointer until the next click.
const CLICK_SLOP: f32 = 4.0;
/// Most of the selection's edges the preview draws while a part is dragged.
const MAX_PREVIEW_SEGMENTS: usize = 60_000;
/// Points along a rotate ring.
const RING_STEPS: usize = 64;

const AXIS_COLORS: [Color32; 3] = [Color32::from_rgb(0xe8, 0x44, 0x44), Color32::from_rgb(0x3c, 0xc0, 0x4a), Color32::from_rgb(0x44, 0x80, 0xff)];
const HOT: Color32 = Color32::from_rgb(0xff, 0xd0, 0x30);
const AXIS_NAMES: [&str; 3] = ["X", "Y", "Z"];
/// The planes of the move gizmo: the two axes each holds (XY, YZ, ZX).
const PLANES: [(usize, usize); 3] = [(0, 1), (1, 2), (2, 0)];
const PLANE_NAMES: [&str; 3] = ["XY", "YZ", "ZX"];

/// Which gizmo DEFAULTGIZMO shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Move,
    Rotate,
    Scale,
}

impl Kind {
    pub(super) fn of(defaultgizmo: u8) -> Option<Kind> {
        match defaultgizmo {
            0 => Some(Kind::Move),
            1 => Some(Kind::Rotate),
            2 => Some(Kind::Scale),
            _ => None,
        }
    }
}

/// A part of a gizmo the pointer can take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    /// Move along an axis (0 X, 1 Y, 2 Z).
    Axis(usize),
    /// Move in a plane ([`PLANES`]).
    Plane(usize),
    /// Move in the view plane, or scale.
    Middle,
    /// Turn about an axis.
    Ring(usize),
}

/// What a dragged part does to the objects.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Change {
    Move(Vec3),
    /// About the gizmo's middle: the axis and the angle in degrees.
    Rotate(Vec3, f64),
    Scale(f64),
}

impl Change {
    fn matrix(&self, o: Vec3) -> Option<Mat4> {
        match *self {
            Change::Move(d) => Some(Mat4::translation(d)),
            Change::Rotate(axis, deg) => Mat4::rotation_about(o, axis, deg.to_radians()),
            Change::Scale(f) => Some(Mat4::scale_about(o, f)),
        }
    }
    /// Whether it leaves the objects where they are.
    fn is_none(&self) -> bool {
        match *self {
            Change::Move(d) => d.len() < 1e-12,
            Change::Rotate(_, deg) => deg.abs() < 1e-9,
            Change::Scale(f) => (f - 1.0).abs() < 1e-9,
        }
    }
}

/// A gizmo in place: its middle, the UCS's axes and its length in the drawing.
#[derive(Clone, Copy, Debug)]
pub(super) struct Gizmo {
    pub o: Vec3,
    pub axes: [Vec3; 3],
    pub len: f64,
    pub kind: Kind,
}

/// Where the gizmo was last drawn on screen: its middle and the ends of its axes (tests drive the
/// pointer with it).
#[cfg(test)]
#[derive(Clone, Copy, Debug)]
pub(super) struct Shown {
    pub center: Pos2,
    pub ends: [Pos2; 3],
    pub kind: Kind,
}

#[cfg(test)]
fn shown_id() -> egui::Id {
    egui::Id::unique("draftcraft_gizmo3d_shown")
}

/// The gizmo as it was last drawn, if one was.
#[cfg(test)]
pub(super) fn shown(ctx: &egui::Context) -> Option<Shown> {
    ctx.data(|d| d.get_temp(shown_id()))
}

/// A part being dragged (kept between frames).
#[derive(Clone, Copy, Debug)]
struct Drag {
    part: Part,
    gizmo: Gizmo,
    /// Where the pointer took the part.
    start: Pos2,
    /// The pointer let go without moving: the part follows it until the next click.
    follow: bool,
    /// The selection it was taken for.
    selection: u64,
}

/// The distance from `p` to the segment `a`–`b`, on screen.
fn seg_dist(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let l2 = ab.length_sq();
    let t = if l2 > 1e-6 { ((p - a).dot(ab) / l2).clamp(0.0, 1.0) } else { 0.0 };
    (a + ab * t - p).length()
}

/// Whether `p` is inside the convex polygon `q` (either winding).
fn inside_convex(p: Pos2, q: &[Pos2]) -> bool {
    let mut sign = 0.0f32;
    for (i, a) in q.iter().enumerate() {
        let Some(b) = q.get((i + 1) % q.len()) else { return false };
        let c = (*b - *a).x * (p - *a).y - (*b - *a).y * (p - *a).x;
        if c.abs() < 1e-6 {
            continue;
        }
        if sign == 0.0 {
            sign = c.signum();
        } else if c.signum() != sign {
            return false;
        }
    }
    sign != 0.0
}

/// Two unit directions across the plane normal to unit `a`, with `u × v = a`.
fn across(a: Vec3) -> (Vec3, Vec3) {
    let t = if a.x.abs() < 0.9 { Vec3::X } else { Vec3::Y };
    let u = a.cross(t).normalized();
    (u, a.cross(u))
}

/// Where the line of sight `(ro, rd)` meets the plane through `o` normal to `n`; `None` when
/// they run side by side.
fn meet_plane(ro: Vec3, rd: Vec3, o: Vec3, n: Vec3) -> Option<Vec3> {
    let dn = rd.dot(n);
    if dn.abs() < 1e-9 {
        return None;
    }
    let p = ro + rd * ((o - ro).dot(n) / dn);
    p.is_finite().then_some(p)
}

/// How far along the axis through `o` with unit direction `a` the line of sight `(ro, rd)`
/// passes nearest; `None` when the axis points along the line of sight.
fn along_axis(ro: Vec3, rd: Vec3, o: Vec3, a: Vec3) -> Option<f64> {
    let b = a.dot(rd);
    let denom = 1.0 - b * b;
    if denom < 1e-6 {
        return None;
    }
    let w = o - ro;
    let t = (b * rd.dot(w) - a.dot(w)) / denom;
    t.is_finite().then_some(t)
}

/// An angle in degrees, kept to a whole degree, and to a multiple of 15° within 2.5° of one.
pub(super) fn snap_angle(deg: f64) -> f64 {
    let step = (deg / 15.0).round() * 15.0;
    if (deg - step).abs() <= 2.5 { step } else { deg.round() }
}

impl Gizmo {
    /// The gizmo for `kind` at `o`, lined up with `ucs` and [`SIZE`] points long on screen.
    pub(super) fn new(pr: &Proj, o: Vec3, ucs: &draftcraft_engine::ucs::UcsFrame, kind: Kind) -> Option<Gizmo> {
        if !pr.front(o) || !o.is_finite() {
            return None;
        }
        let axes = [ucs.x.normalized(), ucs.y.normalized(), ucs.z().normalized()];
        if axes.contains(&Vec3::ZERO) {
            return None;
        }
        // Points per drawing unit at the middle, across the view (the same any way it turns).
        let per_unit = (pr.screen(o + pr.x) - pr.screen(o)).length();
        if !(per_unit.is_finite() && per_unit > 1e-9) {
            return None;
        }
        Some(Gizmo { o, axes, len: f64::from(SIZE / per_unit), kind })
    }

    fn end(&self, i: usize) -> Vec3 {
        self.o + self.axis(i) * self.len
    }

    /// The corners of plane `k`'s square, from the middle out along its two axes: the middle,
    /// on the first axis, across, on the second.
    fn square(&self, k: usize) -> [Vec3; 4] {
        let (i, j) = PLANES.get(k).copied().unwrap_or((0, 1));
        let (a, b) = (self.axis(i) * (self.len * 0.4), self.axis(j) * (self.len * 0.4));
        [self.o, self.o + a, self.o + a + b, self.o + b]
    }

    fn axis(&self, i: usize) -> Vec3 {
        self.axes.get(i).copied().unwrap_or(Vec3::Z)
    }

    /// The ring about axis `i`, on screen.
    fn ring(&self, pr: &Proj, i: usize) -> Vec<Pos2> {
        let (u, v) = across(self.axis(i));
        let r = self.len * 0.85;
        (0..=RING_STEPS)
            .map(|k| {
                let t = std::f64::consts::TAU * k as f64 / RING_STEPS as f64;
                pr.screen(self.o + (u * t.cos() + v * t.sin()) * r)
            })
            .collect()
    }

    /// The part under screen point `at`, if any.
    pub(super) fn hit(&self, pr: &Proj, at: Pos2) -> Option<Part> {
        let c = pr.screen(self.o);
        match self.kind {
            Kind::Move => {
                if (at - c).length() <= REACH + 2.0 {
                    return Some(Part::Middle);
                }
                let axis = (0..3)
                    .map(|i| (i, seg_dist(at, pr.screen(self.o + self.axis(i) * (self.len * 0.15)), pr.screen(self.end(i)))))
                    .filter(|(_, d)| *d <= REACH)
                    .min_by(|a, b| a.1.total_cmp(&b.1));
                if let Some((i, _)) = axis {
                    return Some(Part::Axis(i));
                }
                (0..3).find(|k| inside_convex(at, &self.square(*k).map(|p| pr.screen(p)))).map(Part::Plane)
            }
            // Where rings cross (a ring seen edge on is a line through the others), the one seen
            // most open is taken: turning it follows the pointer best.
            Kind::Rotate => (0..3)
                .map(|i| {
                    let ring = self.ring(pr, i);
                    let d = ring.windows(2).filter_map(|w| Some(seg_dist(at, *w.first()?, *w.get(1)?))).fold(f32::INFINITY, f32::min);
                    (i, d)
                })
                .filter(|(_, d)| *d <= REACH)
                .min_by(|a, b| {
                    let open = |i: usize| 3.0 * (1.0 - self.axis(i).dot(pr.dir).abs() as f32);
                    (a.1 + open(a.0)).total_cmp(&(b.1 + open(b.0)))
                })
                .map(|(i, _)| Part::Ring(i)),
            Kind::Scale => {
                let near_axis = (0..3).any(|i| seg_dist(at, c, pr.screen(self.end(i))) <= REACH);
                let in_middle = inside_convex(at, &[0, 1, 2].map(|i| pr.screen(self.o + self.axis(i) * (self.len * 0.5))));
                (near_axis || in_middle || (at - c).length() <= REACH + 2.0).then_some(Part::Middle)
            }
        }
    }

    /// What dragging `part` from screen point `start` to `at` does.
    pub(super) fn change(&self, pr: &Proj, part: Part, start: Pos2, at: Pos2) -> Option<Change> {
        let (r0, d0) = pr.ray(start);
        let (r1, d1) = pr.ray(at);
        match part {
            Part::Axis(i) => {
                let a = *self.axes.get(i)?;
                let (t0, t1) = (along_axis(r0, d0, self.o, a)?, along_axis(r1, d1, self.o, a)?);
                Some(Change::Move(a * (t1 - t0)))
            }
            Part::Plane(k) => {
                let (i, j) = *PLANES.get(k)?;
                let n = self.axis(i).cross(self.axis(j));
                Some(Change::Move(meet_plane(r1, d1, self.o, n)? - meet_plane(r0, d0, self.o, n)?))
            }
            Part::Middle if self.kind == Kind::Scale => {
                let c = pr.screen(self.o);
                let from = start - c;
                if from.length() < 2.0 {
                    return None;
                }
                let f = 1.0 + f64::from((at - start).dot(from.normalized()) / from.length());
                Some(Change::Scale((f.clamp(0.01, 100.0) * 100.0).round() / 100.0))
            }
            Part::Middle => Some(Change::Move(meet_plane(r1, d1, self.o, pr.dir)? - meet_plane(r0, d0, self.o, pr.dir)?)),
            Part::Ring(i) => {
                let a = *self.axes.get(i)?;
                let (u, v) = across(a);
                // Decided by where the ring was taken, so the way the angle is read can't switch
                // in the middle of a drag.
                let deg = if d0.dot(a).abs() > 0.2 {
                    // The ring seen open: the angle between where it was taken and where the
                    // pointer is now, round its middle in its plane.
                    let (p0, p1) = (meet_plane(r0, d0, self.o, a)? - self.o, meet_plane(r1, d1, self.o, a)? - self.o);
                    let ang = |p: Vec3| p.dot(v).atan2(p.dot(u));
                    let mut d = (ang(p1) - ang(p0)).to_degrees();
                    if d > 180.0 {
                        d -= 360.0;
                    } else if d < -180.0 {
                        d += 360.0;
                    }
                    d
                } else {
                    // Seen nearly edge on: pointer movement along the ring where it was taken,
                    // a ring's circumference of it for each turn.
                    let r = self.len * 0.85;
                    let g = (0..RING_STEPS)
                        .map(|k| {
                            let t = std::f64::consts::TAU * k as f64 / RING_STEPS as f64;
                            self.o + (u * t.cos() + v * t.sin()) * r
                        })
                        .min_by(|p, q| (pr.screen(*p) - start).length().total_cmp(&(pr.screen(*q) - start).length()))?;
                    let tangent = a.cross(g - self.o).normalized();
                    let ts = pr.screen(g + tangent * self.len) - pr.screen(g);
                    let ts = if ts.length() > 1.0 { ts.normalized() } else { vec2(1.0, 0.0) };
                    f64::from((at - start).dot(ts) / (SIZE * 0.85)).to_degrees()
                };
                Some(Change::Rotate(a, snap_angle(deg)))
            }
        }
    }

    /// Paint the gizmo, `hot` lit.
    fn paint(&self, painter: &egui::Painter, pr: &Proj, hot: Option<Part>) {
        let c = pr.screen(self.o);
        let w = 2.0;
        match self.kind {
            Kind::Move => {
                for k in 0..3 {
                    let q: Vec<Pos2> = self.square(k).iter().map(|p| pr.screen(*p)).collect();
                    let (i, j) = PLANES.get(k).copied().unwrap_or((0, 1));
                    let lit = hot == Some(Part::Plane(k));
                    if lit {
                        painter.add(Shape::convex_polygon(q.clone(), HOT.gamma_multiply(0.45), Stroke::NONE));
                    }
                    // Its two outer sides, each the colour of the axis it starts from.
                    if let (Some(a), Some(b), Some(d)) = (q.get(1), q.get(2), q.get(3)) {
                        painter.line_segment([*a, *b], Stroke::new(1.5, if lit { HOT } else { color(i) }));
                        painter.line_segment([*d, *b], Stroke::new(1.5, if lit { HOT } else { color(j) }));
                    }
                }
                for i in 0..3 {
                    let col = if hot == Some(Part::Axis(i)) { HOT } else { color(i) };
                    let e = pr.screen(self.end(i));
                    painter.line_segment([c, e], Stroke::new(w, col));
                    arrow_head(painter, c, e, col);
                }
                let mid = if hot == Some(Part::Middle) { HOT } else { Color32::from_gray(0xe0) };
                painter.rect_filled(Rect::from_center_size(c, vec2(7.0, 7.0)), 1.0, mid);
                painter.rect_stroke(
                    Rect::from_center_size(c, vec2(7.0, 7.0)),
                    1.0,
                    Stroke::new(1.0, Color32::from_gray(0x30)),
                    egui::StrokeKind::Outside,
                );
            }
            Kind::Rotate => {
                for i in 0..3 {
                    let col = if hot == Some(Part::Ring(i)) { HOT } else { color(i) };
                    painter.add(Shape::line(self.ring(pr, i), Stroke::new(w, col)));
                }
                painter.circle_filled(c, 3.5, Color32::from_gray(0xe0));
            }
            Kind::Scale => {
                let lit = hot == Some(Part::Middle);
                let tri: Vec<Pos2> = (0..3).map(|i| pr.screen(self.o + self.axis(i) * (self.len * 0.5))).collect();
                painter.add(Shape::convex_polygon(tri.clone(), if lit { HOT.gamma_multiply(0.45) } else { HOT.gamma_multiply(0.15) }, Stroke::NONE));
                for i in 0..3 {
                    let col = if lit { HOT } else { color(i) };
                    let e = pr.screen(self.end(i));
                    painter.line_segment([c, e], Stroke::new(w, col));
                    painter.rect_filled(Rect::from_center_size(e, vec2(8.0, 8.0)), 1.0, col);
                }
                if let [a, b, d] = tri.as_slice() {
                    painter.add(Shape::closed_line(vec![*a, *b, *d], Stroke::new(1.0, if lit { HOT } else { Color32::from_gray(0xd0) })));
                }
            }
        }
    }
}

fn color(i: usize) -> Color32 {
    AXIS_COLORS.get(i).copied().unwrap_or(HOT)
}

fn arrow_head(painter: &egui::Painter, from: Pos2, tip: Pos2, col: Color32) {
    let d = tip - from;
    if d.length() < 1.0 {
        return;
    }
    let u = d.normalized();
    let n = vec2(-u.y, u.x);
    let base = tip - u * 11.0;
    painter.add(Shape::convex_polygon(vec![tip, base + n * 4.5, base - n * 4.5], col, Stroke::NONE));
}

/// The hint shown by a part under the pointer.
fn hint(part: Part, kind: Kind) -> String {
    match part {
        Part::Axis(i) => crate::tf!("Move along {axis}", axis = AXIS_NAMES.get(i).copied().unwrap_or("")),
        Part::Plane(k) => crate::tf!("Move on the {plane} plane", plane = PLANE_NAMES.get(k).copied().unwrap_or("")),
        Part::Middle if kind == Kind::Scale => crate::tl!("Scale uniformly").to_string(),
        Part::Middle => crate::tl!("Move in the view plane").to_string(),
        Part::Ring(i) => crate::tf!("Rotate about {axis}", axis = AXIS_NAMES.get(i).copied().unwrap_or("")),
    }
}

/// The middle of the selection, kept until the drawing or the selection changes.
fn middle(app: &CadApp, ui: &egui::Ui, scene: &Scene, selected: &HashSet<Handle>, key: u64) -> Option<Vec3> {
    let id = ui.scope_id().with("gizmo3d_middle");
    if let Some((k, s, m)) = ui.data(|d| d.get_temp::<(u64, (u64, u64), Option<Vec3>)>(id))
        && k == key
        && s == scene.key
    {
        return m;
    }
    let hs: Vec<Handle> = selected.iter().copied().collect();
    let m = app.session.middle3d(&hs);
    ui.data_mut(|d| d.insert_temp(id, (key, scene.key, m)));
    m
}

/// Show the gizmo and take its drags. `enabled` is false while a command runs or the view is
/// orbited or panned. Whether the gizmo has the pointer (a part under it or being dragged): the
/// view's own picking, window selection and clicks then leave it alone.
#[allow(clippy::too_many_arguments)]
pub(super) fn show(
    app: &mut CadApp,
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    scene: &Scene,
    pr: &Proj,
    hover: Option<Pos2>,
    inside: bool,
    selected: &HashSet<Handle>,
    enabled: bool,
) -> bool {
    let id = ui.scope_id().with("gizmo3d_drag");
    let mut drag: Option<Drag> = ui.data(|d| d.get_temp(id));
    let kind = Kind::of(app.session.settings.defaultgizmo);
    let key = super::selection_key(selected);
    let gizmo = match kind {
        Some(kind) if enabled && !selected.is_empty() => {
            middle(app, ui, scene, selected, key).and_then(|o| Gizmo::new(pr, o, &app.session.ucs(), kind))
        }
        _ => None,
    };
    let Some(gizmo) = gizmo else {
        ui.data_mut(|d| {
            d.remove::<Drag>(id);
            #[cfg(test)]
            d.remove::<Shown>(shown_id());
        });
        return false;
    };
    #[cfg(test)]
    {
        let shown = Shown { center: pr.screen(gizmo.o), ends: [0, 1, 2].map(|i| pr.screen(gizmo.end(i))), kind: gizmo.kind };
        ui.data_mut(|d| d.insert_temp(shown_id(), shown));
    }
    // A drag taken for another selection (or gizmo) is over.
    if drag.is_some_and(|d| d.selection != key || d.gizmo.kind != gizmo.kind) {
        drag = None;
        ui.data_mut(|d| d.remove::<Drag>(id));
    }
    let (pressed, released, escape) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_released(), i.key_pressed(egui::Key::Escape)));
    let at = hover.filter(|_| inside);
    let Some(mut d) = drag else {
        let hot = at.and_then(|p| gizmo.hit(pr, p));
        gizmo.paint(painter, pr, hot);
        if let (Some(part), Some(p)) = (hot, at) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            label(painter, p, &hint(part, gizmo.kind));
            if pressed {
                let d = Drag { part, gizmo, start: p, follow: false, selection: key };
                ui.data_mut(|m| m.insert_temp(id, d));
            }
        }
        return hot.is_some();
    };
    if escape {
        ui.data_mut(|m| m.remove::<Drag>(id));
        gizmo.paint(painter, pr, None);
        return true;
    }
    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    let now = hover.unwrap_or(d.start);
    let change = d.gizmo.change(pr, d.part, d.start, now);
    // The objects where they would go, and the gizmo with them.
    if let Some(c) = change
        && let Some(m) = c.matrix(d.gizmo.o)
    {
        preview(painter, scene, pr, selected, &m);
        let moved = Gizmo { o: m.apply(d.gizmo.o), ..d.gizmo };
        if d.gizmo.kind == Kind::Move {
            // The line the part keeps to, across the view.
            if let Part::Axis(i) = d.part {
                let (a, b) = (moved.o - moved.axis(i) * (moved.len * 50.0), moved.o + moved.axis(i) * (moved.len * 50.0));
                if let Some((a, b)) = pr.clipped(a, b) {
                    painter.line_segment([pr.screen(a), pr.screen(b)], Stroke::new(1.0, color(i).gamma_multiply(0.8)));
                }
            }
        }
        moved.paint(painter, pr, Some(d.part));
        label(painter, now, &value_text(app, &c));
    } else {
        d.gizmo.paint(painter, pr, Some(d.part));
    }
    if released {
        if !d.follow && (now - d.start).length() < CLICK_SLOP {
            // A click: the part follows the pointer until the next one.
            d.follow = true;
            ui.data_mut(|m| m.insert_temp(id, d));
            return true;
        }
        ui.data_mut(|m| m.remove::<Drag>(id));
        if let Some(c) = change.filter(|c| !c.is_none()) {
            apply(app, selected, d.gizmo.o, c);
        }
        return true;
    }
    ui.ctx().request_repaint();
    true
}

/// The change as the user reads it: the distance moved, the angle turned, the scale factor.
fn value_text(app: &CadApp, c: &Change) -> String {
    match *c {
        Change::Move(d) => super::super::dyn_boxes::distance_text(&app.session, d.len()),
        Change::Rotate(_, deg) => format!("{deg}°"),
        Change::Scale(f) => format!("×{f}"),
    }
}

fn label(painter: &egui::Painter, at: Pos2, text: &str) {
    let t = crate::theme::Tokens::get();
    let galley = painter.layout_no_wrap(text.to_string(), crate::theme::small(), t.text);
    let r = Rect::from_min_size(at + vec2(16.0, 16.0), galley.size() + vec2(10.0, 6.0));
    painter.rect_filled(r, 3.0, t.chrome.gamma_multiply(0.92));
    painter.rect_stroke(r, 3.0, Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
    painter.galley(r.min + vec2(5.0, 3.0), galley, t.text);
}

/// The selected objects' edges carried by `m`.
fn preview(painter: &egui::Painter, scene: &Scene, pr: &Proj, selected: &HashSet<Handle>, m: &Mat4) {
    let ink = Stroke::new(1.2, Color32::from_rgb(0x4d, 0xa3, 0xff));
    for s in scene.segs.iter().filter(|s| selected.contains(&s.handle)).take(MAX_PREVIEW_SEGMENTS) {
        if let Some((a, b)) = pr.clipped(m.apply(s.a), m.apply(s.b)) {
            painter.line_segment([pr.screen(a), pr.screen(b)], ink);
        }
    }
}

/// Run the command the change is: 3DMOVE, 3DROTATE or 3DSCALE on the selection, which stays
/// selected.
fn apply(app: &mut CadApp, selected: &HashSet<Handle>, o: Vec3, c: Change) {
    let mut hs: Vec<Handle> = selected.iter().copied().collect();
    hs.sort();
    let handles: Vec<String> = hs.iter().map(|h| h.hex()).collect();
    let (cmd, params) = match c {
        Change::Move(d) => ("3dmove", json!({ "handles": handles, "delta": [d.x, d.y, d.z] })),
        Change::Rotate(a, deg) => ("3drotate", json!({ "handles": handles, "base": [o.x, o.y, o.z], "axis": [a.x, a.y, a.z], "angle": deg })),
        Change::Scale(f) => ("3dscale", json!({ "handles": handles, "base": [o.x, o.y, o.z], "factor": f })),
    };
    match app.run(cmd, params) {
        Ok(_) => app.session.set_selection(hs),
        Err(e) => app.session.echo(e.to_string()),
    }
}

#[cfg(test)]
mod tests;
