//! A steel part drawn flat, each kind of path on a layer named for it.

use draftcraft_color::Color;
use draftcraft_dstv::plate::{Corner, arc_center, plate_extent};
use draftcraft_dstv::{Marks, Member, Nc1Face, PathKind};
use draftcraft_geom::{PolyVertex, Vec2, Vec3};

use crate::{Circle, Drawing, EntityKind, Layer, LwPolyline, Point, Text};

/// The layer of outside cuts.
pub const OUTSIDE: &str = "CUT-EXTERNAL";
/// The layer of inside cuts: cut-outs, slots and holes.
pub const INSIDE: &str = "CUT-INTERNAL";
/// The layer of marking and scribing.
pub const ETCH: &str = "ETCH";
/// The layer of punch marks.
pub const PUNCH: &str = "PUNCH";
/// The layer of stamped text.
pub const TEXT: &str = "TEXT";

/// Most objects a flat drawing of a member makes.
const MAX_FLAT: usize = 1_000_000;

/// Adds one of the part layers with its own colour when the drawing lacks it.
pub fn ensure_part_layer(d: &mut Drawing, layer: &str) {
    if d.layer(layer).is_none() {
        let color = match layer {
            INSIDE => 1,
            ETCH => 2,
            PUNCH => 3,
            TEXT => 4,
            _ => 7,
        };
        d.layers.push(Layer { color: Color::Index(color), ..Layer::new(layer) });
    }
}

/// Each face of a member drawn flat in its own coordinates (x along the member, y across the face,
/// in mm), the faces one above the other with a gap between: each object with its layer.
pub fn flat_objects(m: &Member, marks: &Marks) -> Vec<(&'static str, EntityKind)> {
    let mut out = Vec::new();
    let mut y0 = 0.0;
    for f in &m.faces {
        let p = &f.plate;
        let (_, width) = plate_extent(&p.outline);
        let at = Vec2::new(0.0, y0);
        out.push((OUTSIDE, polyline(vertices(&p.outline, at), true)));
        for c in p.cutouts.iter().chain(p.slots.iter().map(|s| &s.contour)) {
            out.push((INSIDE, polyline(vertices(c, at), true)));
        }
        for (c, dia) in &p.holes {
            out.push((INSIDE, EntityKind::Circle(Circle { center: Vec3::new(c.x + at.x, c.y + at.y, 0.0), radius: dia / 2.0 })));
        }
        // A plate's `v` and `h` are its one face; a member's face takes the blocks its plate does.
        let has = |face: Nc1Face| m.faces.iter().any(|o| o.face == face);
        let on = |face: Nc1Face| {
            face == f.face
                || m.faces.len() == 1
                || (f.face == Nc1Face::Front && face == Nc1Face::Behind && !has(Nc1Face::Behind))
                || (f.face == Nc1Face::Under && face == Nc1Face::Over && !has(Nc1Face::Over))
        };
        for path in marks.paths.iter().filter(|path| on(path.face)) {
            let layer = match path.kind {
                PathKind::Etch => ETCH,
                PathKind::Punch => PUNCH,
            };
            out.push(match path.points.as_slice() {
                [only] => (layer, EntityKind::Point(Point { p: Vec3::new(only.p.x + at.x, only.p.y + at.y, 0.0), angle: 0.0 })),
                points => {
                    let mut v = vertices(points, at);
                    // Open: nothing leaves the last point.
                    if let Some(last) = v.last_mut() {
                        last.bulge = 0.0;
                    }
                    (layer, polyline(v, false))
                }
            });
        }
        for t in marks.texts.iter().filter(|t| on(t.face)) {
            let text = Text {
                insert: Vec3::new(t.at.x + at.x, t.at.y + at.y, 0.0),
                align_pt: None,
                height: t.height,
                value: t.text.clone(),
                rotation: t.angle.rem_euclid(360.0).to_radians(),
                width_factor: 1.0,
                oblique: 0.0,
                style: "Standard".into(),
                halign: Default::default(),
                valign: Default::default(),
                backwards: false,
                upside_down: false,
            };
            out.push((TEXT, EntityKind::Text(text)));
        }
        if out.len() >= MAX_FLAT {
            out.truncate(MAX_FLAT);
            break;
        }
        y0 += width + (width * 0.5).max(50.0);
    }
    out
}

fn polyline(vertices: Vec<PolyVertex>, closed: bool) -> EntityKind {
    EntityKind::LwPolyline(LwPolyline { vertices, closed, const_width: 0.0, elevation: 0.0, plinegen: false })
}

/// A contour as polyline vertices (an arc's bulge is the tangent of a quarter of its angle,
/// negative clockwise), moved by `at`.
fn vertices(c: &[Corner], at: Vec2) -> Vec<PolyVertex> {
    let n = c.len();
    (0..n)
        .filter_map(|i| {
            let (k, next) = (c.get(i)?, c.get((i + 1) % n)?);
            let bulge = arc_center(k.p, next.p, k.r)
                .map(|m| {
                    let (a0, a1) = ((k.p.y - m.y).atan2(k.p.x - m.x), (next.p.y - m.y).atan2(next.p.x - m.x));
                    let tau = std::f64::consts::TAU;
                    let sweep = if k.r > 0.0 { (a1 - a0).rem_euclid(tau) } else { -(a0 - a1).rem_euclid(tau) };
                    (sweep / 4.0).tan()
                })
                .filter(|b| b.is_finite())
                .unwrap_or(0.0);
            Some(PolyVertex { p: Vec2::new(k.p.x + at.x, k.p.y + at.y), bulge, start_width: 0.0, end_width: 0.0 })
        })
        .collect()
}
