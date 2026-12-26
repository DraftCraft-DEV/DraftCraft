// Copyright (c) 2026 DraftCraft Engineering Ventures {D.E.V.} and contributors.
// SPDX-License-Identifier: MIT OR Apache-2.0

//! A plate made from an NC1 part: its outline, cut-outs, holes and slots, and its thickness.
//!
//! The plate is its outline (`AK`) with the cut-outs (`IK`), slots and round holes (`BO`) inside it,
//! extruded by its thickness: a 2D drawing of its face, or a 3D solid (`draftcraft-io`'s `nc1`).
//! What the drawing can't say the way the file did is listed as [`Loss`]es.
//!
//! Everything here turns values into values; nothing reads a file, so it runs and tests natively.

use crate::nc1::{Nc1Face, Nc1Num, Nc1Part, Nc1Point};

/// The largest plate thickness taken from a file (mm).
pub const MAX_THICKNESS: f64 = 500.0;
/// The most sketch entities (points, lines, circles) a plate may need.
pub const MAX_ENTITIES: usize = 200_000;
/// A hole must keep this much plate between itself and the outline (mm).
const CLEAR: f64 = 1e-4;
/// Points closer than this (mm) are one point.
const JOIN: f64 = 1e-3;
/// How far past its diameter an arc's chord may be and still be an arc (files round to 0.01 mm).
const ARC_SLACK: f64 = 0.02;
/// How far past its diameter an arc's chord may be and still mean a half circle (mm): some programs
/// give a radius a little smaller than half the distance between the arc's ends.
const PAST_DIAMETER: f64 = 0.05;

/// How serious a thing the importer could not carry over is. The words are the host's.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Severity {
    /// Carried over in another form.
    Info,
    /// Carried over, but not as exactly as the file said.
    Degraded,
    /// Not carried over.
    Dropped,
}

impl Severity {
    pub fn word(self) -> &'static str {
        match self {
            Severity::Info => "info",
            Severity::Degraded => "degraded",
            Severity::Dropped => "dropped",
        }
    }
}

/// One thing the file said that the drawing does not say the same way.
#[derive(Clone, Debug)]
pub struct Loss {
    pub severity: Severity,
    pub title: &'static str,
    pub subject: String,
    pub message: String,
    pub code: &'static str,
}

/// A point of the plate's drawing, in mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct P {
    pub x: f64,
    pub y: f64,
}

impl P {
    fn dist(self, o: P) -> f64 {
        (self.x - o.x).hypot(self.y - o.y)
    }
}

/// A corner of a contour and the edge that leaves it: straight when `r` is 0, else an arc of radius
/// |r| to the next corner, counter-clockwise when `r` is positive and clockwise when negative (the
/// face seen from the front), the shorter way round. This is how the files write it: the radius
/// is the third number of an `AK`/`IK` line, and a round cut-out is two half circles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner {
    pub p: P,
    pub r: f64,
}

/// A closed contour: its corners in order, the edge from the last back to the first included.
pub type Contour = Vec<Corner>;

/// The centre of the arc from `a` to `b` with signed radius `r`, or None when the corners are too far
/// apart for that radius (more than a hundredth of a millimetre past the diameter).
pub fn arc_center(a: P, b: P, r: f64) -> Option<P> {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let chord = dx.hypot(dy);
    if !(r.is_finite() && r.abs() > 1e-9) || chord < JOIN || chord > 2.0 * r.abs() + ARC_SLACK {
        return None;
    }
    let h = (r * r - chord * chord / 4.0).max(0.0).sqrt();
    // Counter-clockwise the shorter way: the centre is on the left of the chord.
    let (nx, ny) = (-dy / chord, dx / chord);
    let s = r.signum();
    Some(P { x: (a.x + b.x) / 2.0 + nx * h * s, y: (a.y + b.y) / 2.0 + ny * h * s })
}

/// The area between an arc and its chord, signed as it adds to the contour's signed area. The radius
/// is the one the drawn arc has: when the corners are a hair further apart than the diameter (files
/// round to 0.01 mm), the centre is the chord's middle and the radius half the chord.
fn segment_area(a: P, b: P, r: f64) -> f64 {
    let rad = r.abs().max(a.dist(b) / 2.0);
    let half = (a.dist(b) / (2.0 * rad)).min(1.0);
    let theta = 2.0 * half.asin();
    r.signum() * rad * rad / 2.0 * (theta - theta.sin())
}

/// The contour as a polygon, its arcs cut into short straight pieces (for the inside checks and the
/// bounding box, never for the drawing).
pub fn polygon(c: &[Corner]) -> Vec<P> {
    let n = c.len();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let (Some(k), Some(next)) = (c.get(i), c.get((i + 1) % n)) else { break };
        out.push(k.p);
        let Some(m) = arc_center(k.p, next.p, k.r) else { continue };
        let (a0, a1) = ((k.p.y - m.y).atan2(k.p.x - m.x), (next.p.y - m.y).atan2(next.p.x - m.x));
        let tau = std::f64::consts::TAU;
        let sweep = if k.r > 0.0 { (a1 - a0).rem_euclid(tau) } else { -(a0 - a1).rem_euclid(tau) };
        let steps = ((sweep.abs() / (5f64).to_radians()).ceil() as usize).clamp(2, 72);
        let rad = k.p.dist(m);
        for j in 1..steps {
            let t = a0 + sweep * j as f64 / steps as f64;
            out.push(P { x: m.x + rad * t.cos(), y: m.y + rad * t.sin() });
        }
    }
    out
}

/// A contour's signed area, arcs exact (counter-clockwise is positive).
pub fn contour_area(c: &[Corner]) -> f64 {
    let n = c.len();
    let corners: Vec<P> = c.iter().map(|k| k.p).collect();
    let arcs: f64 = (0..n)
        .filter_map(|i| Some((c.get(i)?, c.get((i + 1) % n)?)))
        .filter(|(k, next)| arc_center(k.p, next.p, k.r).is_some())
        .map(|(k, next)| segment_area(k.p, next.p, k.r))
        .sum();
    area(&corners) + arcs
}

/// What will be drawn and extruded, worked out before anything is written.
#[derive(Debug)]
pub struct Plate {
    pub outline: Contour,
    pub cutouts: Vec<Contour>,
    /// Centre and diameter of each round hole drawn.
    pub holes: Vec<(P, f64)>,
    /// Slotted holes: the two centres the hole runs between, its width, and the slot as a contour.
    pub slots: Vec<Slot>,
    pub thickness: f64,
    pub losses: Vec<Loss>,
}

/// A slotted (long) hole: a `BO` line with `l` after its depth, then how far the hole runs along x
/// and along y, then an angle. The hole is swept from its centre by that run turned counter-clockwise
/// by the angle (two half circles joined by two lines). With angle 0 this is what the DXF files saved
/// with the same parts draw; with angle 90 (`0 12.7 90`) only the turned run keeps the slots of the
/// real files inside their plates and clear of their cut-outs.
#[derive(Debug, Clone)]
pub struct Slot {
    pub from: P,
    pub to: P,
    pub width: f64,
    pub contour: Contour,
}

impl Slot {
    fn new(from: P, to: P, width: f64) -> Option<Slot> {
        let len = from.dist(to);
        if !(len > JOIN && width > 0.0 && width.is_finite()) {
            return None;
        }
        let r = width / 2.0;
        let (ux, uy) = ((to.x - from.x) / len, (to.y - from.y) / len);
        let (nx, ny) = (-uy * r, ux * r);
        let at = |c: P, s: f64| P { x: c.x + nx * s, y: c.y + ny * s };
        // Right side, end cap (counter-clockwise), left side, start cap.
        let contour = vec![
            Corner { p: at(from, -1.0), r: 0.0 },
            Corner { p: at(to, -1.0), r },
            Corner { p: at(to, 1.0), r: 0.0 },
            Corner { p: at(from, 1.0), r },
        ];
        Some(Slot { from, to, width, contour })
    }
}

/// The text of a refusal: the part cannot be a plate.
pub type Refusal = String;

fn positive(n: &Option<Nc1Num>) -> Option<f64> {
    n.as_ref().map(|n| n.value).filter(|v| v.is_finite() && *v > 0.0)
}

fn loss(severity: Severity, title: &'static str, subject: impl Into<String>, message: impl Into<String>, code: &'static str) -> Loss {
    Loss { severity, title, subject: subject.into(), message: message.into(), code }
}

impl Plate {
    /// Works out the plate. `thickness` is the user's own, which replaces the header's.
    pub fn new(part: &Nc1Part, thickness: Option<f64>) -> Result<Plate, Refusal> {
        Plate::new_with(part, thickness, None)
    }

    /// Works out the plate. `small_bevel` (degrees), when given, takes an edge whose bevel angles
    /// are all no steeper than it as a square edge: some programs write tiny angles on every edge.
    pub fn new_with(part: &Nc1Part, thickness: Option<f64>, small_bevel: Option<f64>) -> Result<Plate, Refusal> {
        let h = &part.header;
        let code = h.code.trim().to_ascii_uppercase();
        if !(code.is_empty() || matches!(code.as_str(), "B" | "BL" | "PL" | "FL")) {
            return Err(format!(
                "this part is a rolled profile (profile `{}`, code `{}`); only plates are built so far",
                h.profile.trim(),
                h.code.trim()
            ));
        }
        let mut losses = Vec::new();
        let mut outline = Vec::new();
        if let Some(c) = part.outlines.first() {
            outline = loop_of(&c.points);
            if part.outlines.len() > 1 {
                losses.push(loss(
                    Severity::Dropped,
                    "Outlines that were not used",
                    format!("{} outlines", part.outlines.len()),
                    "The plate is drawn from the first outline (AK block); the others were left out.",
                    "nc1.extra-outline",
                ));
            }
        }
        if outline.is_empty() {
            // The width is the larger of `height` and the flange width (programs put the width in one
            // and the thickness in the other).
            let (Some(l), Some(w)) = (positive(&h.length), [positive(&h.height), positive(&h.flange_width)].into_iter().flatten().reduce(f64::max))
            else {
                return Err("the file has no outline, and no length and width to make a rectangle from".into());
            };
            losses.push(loss(
                Severity::Degraded,
                "Outline made from the header",
                "outline",
                "The file has no outline (AK block): the plate is the rectangle its length and width give.",
                "nc1.no-outline",
            ));
            outline = [(0.0, 0.0), (l, 0.0), (l, w), (0.0, w)].into_iter().map(|(x, y)| Corner { p: P { x, y }, r: 0.0 }).collect();
        }
        if outline.len() < 2 || contour_area(&outline).abs() < 1e-9 {
            return Err("the plate's outline has no area".into());
        }
        // A plate's header gives its width and its thickness, but programs put them in different
        // fields: most write the width as `height` and the thickness in the flange and web fields;
        // some write the thickness as `height` and the sheet's width in the others. A plate is
        // no thicker than its outline is wide (a square bar is as thick as wide), so its thickness is the
        // smallest of them that is not.
        let (w, l) = plate_extent(&outline);
        let narrow = w.min(l);
        let header_thickness = [&h.height, &h.flange_width, &h.flange_thickness, &h.web_thickness]
            .into_iter()
            .filter_map(positive)
            .filter(|t| *t <= narrow + JOIN)
            .fold(None, |m: Option<f64>, v| Some(m.map_or(v, |m| m.min(v))));
        let thickness = thickness.filter(|t| t.is_finite() && *t > 0.0).or(header_thickness).filter(|t| *t <= MAX_THICKNESS).ok_or(
            "the file gives no usable plate thickness (more than 0, at most 500 mm, and no thicker than the plate is wide); set the thickness option",
        )?;
        let contours = || part.outlines.iter().chain(&part.cutouts).flat_map(|c| &c.points);
        // Radii the arc cannot be drawn with (corners further apart than the diameter): drawn straight.
        let mut bad_arcs = 0usize;
        bad_arcs += bad_radii(&outline);
        let any_bevel = |p: &&Nc1Point| p.rest.iter().any(|n| n.value.abs() > 1e-9);
        // The bevel fields come in pairs: an angle, then the land (blunting) under it.
        let steep = |p: &&Nc1Point, limit: f64| p.rest.iter().step_by(2).any(|n| n.value.abs() > limit);
        let (bevels, small) = match small_bevel {
            Some(limit) => {
                let all = contours().filter(any_bevel).count();
                let real = contours().filter(|p| steep(p, limit)).count();
                (real, all.saturating_sub(real))
            }
            None => (contours().filter(any_bevel).count(), 0),
        };
        if small > 0 {
            losses.push(loss(
                Severity::Info,
                "Small edge bevels taken as square",
                format!("{small} edge(s)"),
                format!(
                    "Edges whose bevel angles are all {} degrees or less were taken as square, as the import option asks.",
                    small_bevel.unwrap_or(0.0)
                ),
                "nc1.edge-bevel-small",
            ));
        }
        if bevels > 0 {
            losses.push(loss(
                Severity::Dropped,
                "Edge bevels left out",
                format!("{bevels} edge(s)"),
                "Edges with weld preparation (bevel angles after the radius on AK/IK lines) were cut square.",
                "nc1.edge-bevel",
            ));
        }
        let polygon_outline = polygon(&outline);
        let mut cutouts = Vec::new();
        for (n, c) in part.cutouts.iter().enumerate() {
            let l = loop_of(&c.points);
            bad_arcs += bad_radii(&l);
            if l.len() >= 2 && contour_area(&l).abs() > 1e-9 && polygon(&l).iter().all(|q| inside(&polygon_outline, *q, CLEAR)) {
                cutouts.push(l);
            } else {
                losses.push(loss(
                    Severity::Dropped,
                    "Cut-outs that were left out",
                    format!("cut-out {}", n + 1),
                    "A cut-out (IK block) that is not wholly inside the plate, or has no area, was left out.",
                    "nc1.cutout-skipped",
                ));
            }
        }
        let mut holes = Vec::new();
        let mut slots = Vec::new();
        let (mut flange, mut outside, mut extra, mut marks) = (0usize, 0usize, 0usize, 0usize);
        for hole in &part.holes {
            if !matches!(hole.face, None | Some(Nc1Face::Front) | Some(Nc1Face::Behind)) {
                flange += 1;
                continue;
            }
            let (c, d) = (P { x: hole.x.value, y: hole.y.value }, hole.diameter.value);
            // A hole of diameter 0 is a mark (a centre punch), not a hole.
            if d.abs() < 1e-9 {
                marks += 1;
                continue;
            }
            if !(d.is_finite() && d > 0.0) || !inside(&polygon_outline, c, d / 2.0 + CLEAR) {
                outside += 1;
                continue;
            }
            // After the diameter: the depth (0 is through), then for a slot `l` and its run.
            let depth = hole.rest.first();
            let is_slot = depth.is_some_and(|n| n.suffix.contains('l'));
            let (rx, ry) = (hole.rest.get(1).map_or(0.0, |n| n.value), hole.rest.get(2).map_or(0.0, |n| n.value));
            let turn = hole.rest.get(3).map_or(0.0, |n| n.value).to_radians();
            let (sin, cos) = if turn.is_finite() { turn.sin_cos() } else { (0.0, 1.0) };
            let run = (rx * cos - ry * sin, rx * sin + ry * cos);
            let blind = depth.is_some_and(|n| n.value.abs() > 1e-9);
            if is_slot && (run.0.abs() > JOIN || run.1.abs() > JOIN) {
                let to = P { x: c.x + run.0, y: c.y + run.1 };
                match Slot::new(c, to, d) {
                    Some(slot) if polygon(&slot.contour).iter().all(|q| inside(&polygon_outline, *q, CLEAR)) => {
                        extra += usize::from(blind);
                        slots.push(slot);
                    }
                    _ => outside += 1,
                }
                continue;
            }
            // Fields a round through hole does not need: a depth, or values past the slot's.
            extra += usize::from(blind || hole.rest.iter().skip(1).any(|n| n.value.abs() > 1e-9) && !is_slot);
            holes.push((c, d));
        }
        if flange > 0 {
            losses.push(loss(
                Severity::Dropped,
                "Holes on a flange face",
                format!("{flange} hole(s)"),
                "A plate has no flange faces, so holes marked u or o were left out.",
                "nc1.hole-flange",
            ));
        }
        if outside > 0 {
            losses.push(loss(
                Severity::Dropped,
                "Holes outside the plate",
                format!("{outside} hole(s)"),
                "Holes with no diameter, or not wholly inside the plate, were left out.",
                "nc1.hole-outside",
            ));
        }
        // A hole wholly inside a slot or a cut-out (programs write a slot and a hole at its middle)
        // is part of it: cutting it again would count its area twice.
        let openings: Vec<Vec<P>> = slots.iter().map(|s: &Slot| polygon(&s.contour)).chain(cutouts.iter().map(|c| polygon(c))).collect();
        let before = holes.len();
        // A little slack: the openings are polygons whose half circles cut in by up to 0.1% of their radius.
        holes.retain(|(c, d): &(P, f64)| !openings.iter().any(|o| inside(o, *c, d / 2.0 * 0.995)));
        // The same hole twice.
        let mut kept: Vec<(P, f64)> = Vec::with_capacity(holes.len());
        for h in holes {
            if !kept.iter().any(|k| k.0.dist(h.0) <= JOIN && k.1 >= h.1 - JOIN) {
                kept.push(h);
            }
        }
        let holes = kept;
        let inner = before - holes.len();
        if inner > 0 {
            losses.push(loss(
                Severity::Info,
                "Holes inside a slot or cut-out",
                format!("{inner} hole(s)"),
                "Holes that lie wholly inside a slot, a cut-out or another hole are part of it and are not drawn again.",
                "nc1.hole-inside",
            ));
        }
        if marks > 0 {
            losses.push(loss(
                Severity::Dropped,
                "Punch marks left out",
                format!("{marks} mark(s)"),
                "BO lines with a diameter of 0 mark a point (a centre punch), not a hole; a 3D solid does not carry them.",
                "nc1.hole-mark",
            ));
        }
        if extra > 0 {
            losses.push(loss(
                Severity::Degraded,
                "Holes cut as plain round holes",
                format!("{extra} hole(s)"),
                "Holes with a depth or other extra fields were cut through the plate.",
                "nc1.hole-extra",
            ));
        }
        if bad_arcs > 0 {
            losses.push(loss(
                Severity::Degraded,
                "Arcs drawn straight",
                format!("{bad_arcs} edge(s)"),
                "Edges whose radius is smaller than half the distance between their corners cannot be arcs; they were drawn straight.",
                "nc1.arc-straight",
            ));
        }
        let entities = (outline.len() + cutouts.iter().map(Vec::len).sum::<usize>() + slots.len().saturating_mul(4))
            .saturating_mul(3)
            .saturating_add(holes.len().saturating_mul(2));
        if entities > MAX_ENTITIES {
            return Err(format!("the plate needs {entities} sketch entities; at most {MAX_ENTITIES} are built"));
        }
        for n in &part.notes {
            losses.push(loss(Severity::Info, "Lines of the file that were skipped", n.clone(), n.clone(), "nc1.note"));
        }
        for b in &part.other {
            let what = match b.code.as_str() {
                "SI" | "PU" | "KO" => "A 3D solid does not carry markings; they stay in the file the part keeps.",
                "KA" => "The bending block is kept in the drawing's read notes, not drawn on the plate.",
                _ => "This block is kept in the drawing's read notes, as the file wrote it.",
            };
            losses.push(loss(Severity::Info, "Parts of the file kept as text", b.code.clone(), what, "nc1.kept-block"));
        }
        Ok(Plate { outline, cutouts, holes, slots, thickness, losses })
    }

    /// The area of the plate's face in mm²: the outline less the cut-outs and the holes.
    pub fn area(&self) -> f64 {
        let cut: f64 = self.cutouts.iter().chain(self.slots.iter().map(|s| &s.contour)).map(|c| contour_area(c).abs()).sum();
        let holes: f64 = self.holes.iter().map(|(_, d)| std::f64::consts::PI * d * d / 4.0).sum();
        contour_area(&self.outline).abs() - cut - holes
    }

    /// The volume the solid should measure, in mm³ (holes inside cut-outs are not told apart).
    pub fn volume(&self) -> f64 {
        self.area() * self.thickness
    }
}

/// How many of a contour's edges carry a radius that cannot make an arc.
fn bad_radii(c: &[Corner]) -> usize {
    let n = c.len();
    (0..n).filter(|&i| c.get(i).zip(c.get((i + 1) % n)).is_some_and(|(k, next)| k.r.abs() > 1e-9 && arc_center(k.p, next.p, k.r).is_none())).count()
}

/// The points that bound a contour: its corners and, on each arc, the points that face straight
/// left, right, up or down when the arc passes them (so the box is exact, as the solid's is).
fn extremes(c: &[Corner]) -> Vec<P> {
    let n = c.len();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let (Some(k), Some(next)) = (c.get(i), c.get((i + 1) % n)) else { break };
        out.push(k.p);
        let Some(m) = arc_center(k.p, next.p, k.r) else { continue };
        let tau = std::f64::consts::TAU;
        let (a0, a1) = ((k.p.y - m.y).atan2(k.p.x - m.x), (next.p.y - m.y).atan2(next.p.x - m.x));
        // Counter-clockwise from `lo` by `sweep`.
        let (lo, sweep) = if k.r > 0.0 { (a0, (a1 - a0).rem_euclid(tau)) } else { (a1, (a0 - a1).rem_euclid(tau)) };
        let rad = k.p.dist(m);
        for q in 0..4 {
            let at = f64::from(q) * std::f64::consts::FRAC_PI_2;
            if (at - lo).rem_euclid(tau) <= sweep {
                out.push(P { x: m.x + rad * at.cos(), y: m.y + rad * at.sin() });
            }
        }
    }
    out
}

/// The width and height of the outline's bounding box, arcs included.
pub fn plate_extent(outline: &[Corner]) -> (f64, f64) {
    let (mut lo, mut hi) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
    for p in extremes(outline) {
        lo = (lo.0.min(p.x), lo.1.min(p.y));
        hi = (hi.0.max(p.x), hi.1.max(p.y));
    }
    if lo.0 > hi.0 { (0.0, 0.0) } else { (hi.0 - lo.0, hi.1 - lo.1) }
}

/// A contour's corners as a closed loop: the repeated closing point and repeated points dropped. A
/// corner's radius belongs to the edge that leaves it; the closing point's radius is the first
/// edge's again and is not used.
fn loop_of(points: &[Nc1Point]) -> Contour {
    let mut out: Contour = Vec::new();
    for p in points {
        let q = P { x: p.x.value, y: p.y.value };
        let r = p.radius.as_ref().map_or(0.0, |n| n.value);
        let r = if r.is_finite() { r } else { 0.0 };
        match out.last_mut() {
            // A repeated point: the edge leaving it is the one leaving the last copy.
            Some(l) if l.p.dist(q) <= JOIN => l.r = r,
            _ => out.push(Corner { p: q, r }),
        }
    }
    while out.len() > 1 && out.first().zip(out.last()).is_some_and(|(a, b)| a.p.dist(b.p) <= JOIN) {
        out.pop();
    }
    half_circles(&mut out, true);
    out
}

/// Makes each arc whose chord is its diameter, to within what the files round (0.01 mm), the half
/// circle it was before the rounding. Near a half circle a rounded radius moves the centre by far
/// more than itself: a slot end 23.81 mm wide with its radius given as 11.91 would come out 0.34 mm
/// too shallow. A radius a little too small for the arc's ends has no arc at all; the half circle is
/// the one nearest to it, where a straight line would lose the whole round end.
pub(crate) fn half_circles(c: &mut [Corner], closed: bool) {
    let n = c.len();
    for i in 0..if closed { n } else { n.saturating_sub(1) } {
        let Some(next) = c.get((i + 1) % n).map(|k| k.p) else { break };
        let Some(k) = c.get_mut(i) else { break };
        let chord = k.p.dist(next);
        let past = chord - 2.0 * k.r.abs();
        if k.r.abs() > 1e-9 && chord >= JOIN && (-ARC_SLACK - 1e-9..=PAST_DIAMETER + 1e-9).contains(&past) {
            k.r = k.r.signum() * chord / 2.0;
        }
    }
}

/// The corners with each arc of more than 120 degrees cut in two at its middle, so that rounding
/// its corners and its radius to the files' 0.01 mm moves it no more than about as much, in whatever
/// program reads the file (see [`half_circles`]).
pub fn narrow_arcs(c: &[Corner], closed: bool) -> Contour {
    let n = c.len();
    let mut out = Vec::with_capacity(n);
    for (i, k) in c.iter().enumerate() {
        out.push(*k);
        let Some(next) = c.get((i + 1) % n).filter(|_| closed || i + 1 < n) else { continue };
        if arc_center(k.p, next.p, k.r).is_none() {
            continue;
        }
        let chord = k.p.dist(next.p);
        let r = k.r.abs().max(chord / 2.0);
        // The chord of 120 degrees is the radius times the root of 3.
        if chord <= r * 1.733 {
            continue;
        }
        // The arc lies to the right of its chord when it runs counter-clockwise.
        let rise = (r - (r * r - chord * chord / 4.0).max(0.0).sqrt()) * k.r.signum() / chord;
        let p = P { x: (k.p.x + next.p.x) / 2.0 + (next.p.y - k.p.y) * rise, y: (k.p.y + next.p.y) / 2.0 - (next.p.x - k.p.x) * rise };
        out.push(Corner { p, r: k.r });
    }
    out
}

/// A polygon's signed area (counter-clockwise is positive).
pub fn area(poly: &[P]) -> f64 {
    let n = poly.len();
    (0..n).filter_map(|i| Some((poly.get(i)?, poly.get((i + 1) % n)?))).map(|(a, b)| a.x * b.y - b.x * a.y).sum::<f64>() / 2.0
}

/// Is the point inside the polygon, at least `clear` from its edges?
fn inside(poly: &[P], q: P, clear: f64) -> bool {
    let n = poly.len();
    let mut crossings = false;
    for i in 0..n {
        let (Some(a), Some(b)) = (poly.get(i), poly.get((i + 1) % n)) else { return false };
        if segment_distance(q, *a, *b) < clear {
            return false;
        }
        if (a.y > q.y) != (b.y > q.y) && q.x < (b.x - a.x) * (q.y - a.y) / (b.y - a.y) + a.x {
            crossings = !crossings;
        }
    }
    crossings
}

fn segment_distance(p: P, a: P, b: P) -> f64 {
    let (abx, aby) = (b.x - a.x, b.y - a.y);
    let len2 = abx * abx + aby * aby;
    let t = if len2 <= 0.0 { 0.0 } else { (((p.x - a.x) * abx + (p.y - a.y) * aby) / len2).clamp(0.0, 1.0) };
    p.dist(P { x: a.x + abx * t, y: a.y + aby * t })
}

#[cfg(test)]
mod tests;
