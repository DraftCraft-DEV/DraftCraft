//! NC1OUT: a plate drawn in DraftCraft written as a DSTV NC file for a cutting machine. The
//! largest closed polyline in model space (or the one chosen) is the plate, the closed polylines
//! inside it its cut-outs and the circles inside it its holes; the thickness is given. The file is
//! written by `draftcraft-dstv`, the same writer as D.E.V.'s NC1 plugins.

use draftcraft_doc::{Drawing, Entity, EntityKind, Handle};
use draftcraft_dstv::nc1::{Nc1Contour, Nc1Face, Nc1Header, Nc1Hole, Nc1Num, Nc1Part, Nc1Point};
use draftcraft_geom::{PolyVertex, Vec2};
use serde_json::{Value, json};

use super::{CommandSpec, bad, str_param};
use crate::{Result, Session};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("nc1out", "Export NC1 Plate (DSTV)...", run_nc1out)
            .menu(&["File", "Export NC1 Plate (DSTV)..."])
            .params("{thickness (in drawing units), path? (else returns the file's text as `text`), outline?: handle (a closed polyline; default the largest in model space), piece?, order?, drawing?, phase?, grade?, quantity?: (default 1)} → {path? | text, bytes, holes, cutouts, skipped}: the plate's outline, the closed polylines inside it as cut-outs and the circles inside it as holes, as a DSTV NC file in millimetres")
            .interactive(|_| Ok(Box::new(Nc1OutM::default())))
            .noundo()
    ]
}

/// What an NC1 file written from a drawing says about the part.
#[derive(Clone, Debug, Default)]
pub struct PlateInfo {
    pub order: String,
    pub drawing: String,
    pub phase: String,
    pub piece: String,
    pub grade: String,
    pub quantity: u32,
}

/// Most holes and cut-outs looked at when writing a plate.
const MAX_WRITE: usize = 500_000;

/// A plate drawn in model space as an NC1 file: `outline` (a closed polyline; else the largest
/// closed polyline in model space) is the plate, the closed polylines inside it its cut-outs, the
/// circles inside it its holes; `thickness` in drawing units. Coordinates are written in
/// millimetres, moved so the plate's lower left corner is at 0,0. Returns the file's text and how
/// many objects inside the outline were not written (open curves, text, other kinds).
pub fn write_plate(d: &Drawing, outline: Option<Handle>, thickness: f64, info: &PlateInfo) -> std::result::Result<(String, usize), String> {
    let mm = d.mm_per_unit();
    let t = thickness * mm;
    if !(t.is_finite() && t > 0.0 && t <= draftcraft_dstv::plate::MAX_THICKNESS) {
        return Err("NC1: the thickness must be more than 0 and at most 500 mm".to_string());
    }
    let closed = |e: &Entity| match &e.kind {
        EntityKind::LwPolyline(p) if p.closed && p.vertices.len() >= 3 => Some(p.vertices.clone()),
        _ => None,
    };
    let area = |vs: &[PolyVertex]| draftcraft_geom::Polyline { vertices: vs.to_vec(), closed: true }.area();
    let outer: Vec<PolyVertex> = match outline {
        Some(h) => d
            .model
            .iter()
            .find(|e| e.handle == h)
            .map(|e| &**e)
            .and_then(closed)
            .ok_or_else(|| "NC1: the plate's outline must be a closed polyline".to_string())?,
        None => d
            .model
            .iter()
            .filter_map(|e| closed(e))
            .max_by(|a, b| area(a).abs().total_cmp(&area(b).abs()))
            .ok_or_else(|| "NC1: draw the plate's outline as a closed polyline".to_string())?,
    };
    // The plate reaches as far as its arcs do, and what lies in a round end is inside it.
    let edge = draftcraft_geom::Polyline { vertices: outer.clone(), closed: true };
    let draftcraft_geom::Bounds2 { min, max } = edge.bounds();
    let poly = edge.tessellate(0.01 / mm);
    let inside = |p: Vec2| draftcraft_geom::point_in_polygon(&poly, p);
    let to_mm = |p: Vec2| ((p.x - min.x) * mm, (p.y - min.y) * mm);
    let num = |v: f64| Nc1Num { value: (v * 100.0).round() / 100.0, suffix: String::new() };
    let contour = |vs: &[PolyVertex], ccw: bool| -> Nc1Contour {
        // The files run an outline counter-clockwise and say each arc by its radius (positive
        // counter-clockwise) on the corner it leaves.
        // Twice, as half of a nearly full circle is still a wide arc.
        let mut vs: Vec<PolyVertex> = split_arcs(&split_arcs(vs, WIDE), WIDE);
        let a = area(&vs);
        if (a < 0.0) == ccw {
            vs.reverse();
            let n = vs.len();
            let bulges: Vec<f64> = (0..n).map(|i| -vs.get((i + 1) % n).map_or(0.0, |v| v.bulge)).collect();
            for (v, b) in vs.iter_mut().zip(bulges) {
                v.bulge = b;
            }
        }
        let n = vs.len();
        let mut points: Vec<Nc1Point> = (0..=n)
            .filter_map(|i| {
                let v = vs.get(i % n)?;
                let next = vs.get((i + 1) % n)?;
                let (x, y) = to_mm(v.p);
                let r = if v.bulge.abs() > 1e-9 && i < n {
                    let chord = v.p.dist(next.p) * mm;
                    let theta = 4.0 * v.bulge.atan();
                    (chord / (2.0 * (theta / 2.0).sin())).abs() * v.bulge.signum()
                } else {
                    0.0
                };
                Some(Nc1Point { face: Some(Nc1Face::Front), x: num(x), y: num(y), radius: Some(num(r)), rest: Vec::new() })
            })
            .collect();
        if points.len() > n {
            // The last point closes the contour on the first, as the files write it.
            if let Some(last) = points.last_mut() {
                last.radius = Some(num(0.0));
            }
        }
        Nc1Contour { points }
    };
    let mut part = Nc1Part::default();
    part.outlines.push(contour(&outer, true));
    let mut skipped = 0usize;
    for e in d.model.iter().take(MAX_WRITE) {
        match &e.kind {
            EntityKind::Circle(c) if inside(Vec2::new(c.center.x, c.center.y)) => {
                let (x, y) = to_mm(Vec2::new(c.center.x, c.center.y));
                part.holes.push(Nc1Hole {
                    face: Some(Nc1Face::Front),
                    x: num(x),
                    y: num(y),
                    diameter: num(2.0 * c.radius * mm),
                    rest: vec![num(0.0)],
                });
            }
            EntityKind::LwPolyline(p) if p.closed && p.vertices.len() >= 2 && p.vertices != outer => {
                if p.vertices.iter().all(|v| inside(v.p)) {
                    part.cutouts.push(contour(&p.vertices, false));
                }
            }
            k if !matches!(k, EntityKind::LwPolyline(_) | EntityKind::Circle(_)) => {
                let b = draftcraft_doc::entity_bounds(d, e, 0);
                if inside(b.min) && inside(b.max) {
                    skipped += 1;
                }
            }
            _ => {}
        }
    }
    let (l, w) = ((max.x - min.x) * mm, (max.y - min.y) * mm);
    let s = |v: &str| v.trim().to_string();
    part.header = Nc1Header {
        order: s(&info.order),
        drawing: s(&info.drawing),
        phase: s(&info.phase),
        piece: s(&info.piece),
        steel_grade: s(&info.grade),
        quantity: Some(Nc1Num { value: f64::from(info.quantity.max(1)), suffix: String::new() }),
        profile: format!("PL{}", num(t).value),
        code: "B".into(),
        length: Some(num(l)),
        height: Some(num(w)),
        flange_width: Some(num(t)),
        flange_thickness: Some(num(t)),
        web_thickness: Some(num(t)),
        radius: Some(num(0.0)),
        rest: Vec::new(),
    };
    Ok((draftcraft_dstv::write_nc1(&part), skipped))
}

fn run_nc1out(s: &mut Session, p: &Value) -> Result<Value> {
    let thickness = p
        .get("thickness")
        .and_then(Value::as_f64)
        .filter(|t| t.is_finite() && *t > 0.0)
        .ok_or_else(|| bad("nc1out", "`thickness` (the plate's thickness, in drawing units) is required"))?;
    let outline = match p.get("outline") {
        None | Some(Value::Null) => None,
        Some(v) => Some(
            v.as_str()
                .and_then(draftcraft_doc::Handle::parse_hex)
                .or_else(|| v.as_u64().map(draftcraft_doc::Handle))
                .ok_or_else(|| bad("nc1out", "`outline` must be a closed polyline's handle"))?,
        ),
    };
    let text = |k: &str| str_param(p, k).unwrap_or_default().chars().take(200).collect::<String>();
    let quantity = p.get("quantity").and_then(Value::as_u64).map_or(1, |q| u32::try_from(q.clamp(1, 1_000_000)).unwrap_or(1));
    let info =
        PlateInfo { order: text("order"), drawing: text("drawing"), phase: text("phase"), piece: text("piece"), grade: text("grade"), quantity };
    let (nc1, skipped) = write_plate(s.doc()?, outline, thickness, &info).map_err(|e| bad("nc1out", e))?;
    let part = draftcraft_dstv::read_nc1(&nc1).map_err(|e| bad("nc1out", e))?;
    let (holes, cutouts) = (part.holes.len(), part.cutouts.len());
    let path = str_param(p, "path");
    let folder = path.and_then(super::file::new_folder);
    let mut r = match path {
        Some(path) => {
            super::exchange::write_file("nc1out", path, nc1.as_bytes())?;
            json!({ "path": path, "bytes": nc1.len(), "holes": holes, "cutouts": cutouts, "skipped": skipped, "message": format!("Wrote the plate to {path}") })
        }
        None => json!({ "text": nc1, "bytes": nc1.len(), "holes": holes, "cutouts": cutouts, "skipped": skipped }),
    };
    if skipped > 0 {
        s.echo(format!("NC1OUT: {skipped} object(s) inside the plate are not holes or cut-outs and were not written."));
    }
    super::file::report_new_folder(s, &mut r, folder);
    Ok(r)
}

/// NC1OUT at the command line: the file's name, the plate's thickness, then its outline (Enter
/// takes the largest closed polyline).
#[derive(Default)]
struct Nc1OutM {
    path: Option<String>,
    thickness: Option<f64>,
}

impl crate::Interactive for Nc1OutM {
    fn name(&self) -> &'static str {
        "NC1OUT"
    }
    fn prompt(&self, _s: &Session) -> crate::Prompt {
        match (&self.path, self.thickness) {
            (None, _) => crate::Prompt::new("Enter NC1 file name", crate::Accept::TEXT),
            (Some(_), None) => crate::Prompt::new("Specify plate thickness", crate::Accept::NUMBER),
            (Some(_), Some(_)) => crate::Prompt::new("Select the plate outline <largest closed polyline>", crate::Accept::SELECT),
        }
    }
    fn input(&mut self, s: &mut Session, i: crate::Input) -> Result<crate::Step> {
        use crate::{Input, Step};
        let finish = |s: &mut Session, path: &str, t: f64, outline: Option<draftcraft_doc::Handle>| -> Result<Step> {
            let mut p = json!({ "path": path, "thickness": t });
            if let Some(h) = outline {
                p["outline"] = json!(h.hex());
            }
            let r = run_nc1out(s, &p)?;
            s.echo(format!("Wrote {} with {} hole(s) and {} cut-out(s).", path, r["holes"], r["cutouts"]));
            Ok(Step::Done)
        };
        match (&self.path, self.thickness, i) {
            (_, _, Input::Cancel) => Ok(Step::Done),
            (None, _, Input::Text(t)) => {
                let t = t.trim().trim_matches('"');
                if t.is_empty() {
                    return Ok(Step::Continue);
                }
                let mut path = t.to_string();
                if std::path::Path::new(&path).extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default() != "nc1" {
                    path.push_str(".nc1");
                }
                self.path = Some(path);
                Ok(Step::Continue)
            }
            (Some(_), None, Input::Text(t)) => {
                let v = super::machines::number(&t)
                    .filter(|v| v.is_finite() && *v > 0.0)
                    .ok_or_else(|| bad("nc1out", "Requires a thickness greater than 0."))?;
                self.thickness = Some(v);
                Ok(Step::Continue)
            }
            (Some(path), Some(t), Input::Enter) => {
                let path = path.clone();
                finish(s, &path, t, None)
            }
            (Some(path), Some(t), Input::Pick(hs)) => {
                let path = path.clone();
                finish(s, &path, t, hs.first().copied())
            }
            _ => Ok(Step::Continue),
        }
    }
}

/// The bulge of an arc of 120 degrees. The files give an arc by its radius alone, which a reader takes
/// the shorter way round, and round it to 0.01 mm. Near a half circle that rounding moves the arc by
/// far more (0.34 mm for a slot end 23.81 mm wide whose radius it rounds up), so wider arcs are
/// written in pieces, which it can't bend.
const WIDE: f64 = 0.5774;

/// The contour with each arc of a larger bulge than `widest` cut in two at its middle.
fn split_arcs(vs: &[PolyVertex], widest: f64) -> Vec<PolyVertex> {
    let n = vs.len();
    let mut out = Vec::with_capacity(n * 2);
    for (i, v) in vs.iter().enumerate() {
        let Some(next) = vs.get((i + 1) % n) else { continue };
        if v.bulge.is_finite() && v.bulge.abs() > widest {
            // The arc's middle lies off the chord's middle by half the bulge times the chord,
            // to the right of the chord for a counter-clockwise arc.
            let (d, m) = (next.p - v.p, Vec2::new((v.p.x + next.p.x) / 2.0, (v.p.y + next.p.y) / 2.0));
            let mid = Vec2::new(m.x + v.bulge / 2.0 * d.y, m.y - v.bulge / 2.0 * d.x);
            let half = (v.bulge.atan() / 2.0).tan();
            out.push(PolyVertex { bulge: half, ..*v });
            out.push(PolyVertex { p: mid, bulge: half, start_width: v.end_width, end_width: v.end_width });
        } else {
            out.push(*v);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use draftcraft_geom::Vec3;

    /// A plate drawn off the origin, with a hole inside it and a circle outside it.
    #[test]
    fn a_plate_drawn_in_draftcraft_writes_and_reads_back() {
        let mut d = Drawing::new_metric();
        d.header.set_i64("INSUNITS", 4);
        let pts = [(10.0, 10.0), (310.0, 10.0), (310.0, 160.0), (10.0, 160.0)];
        let outline = draftcraft_doc::LwPolyline {
            vertices: pts.iter().map(|(x, y)| PolyVertex::new(Vec2::new(*x, *y))).collect(),
            closed: true,
            const_width: 0.0,
            elevation: 0.0,
            plinegen: false,
        };
        let h = d.new_handle();
        d.model.push(Entity::new(h, EntityKind::LwPolyline(outline)));
        for x in [60.0, 900.0] {
            let c = d.new_handle();
            d.model.push(Entity::new(c, EntityKind::Circle(draftcraft_doc::Circle { center: Vec3::new(x, 60.0, 0.0), radius: 11.0 })));
        }
        let info = PlateInfo { piece: "P7".into(), grade: "S355".into(), quantity: 3, ..PlateInfo::default() };
        let (text, skipped) = write_plate(&d, None, 12.0, &info).expect("writes");
        assert_eq!(skipped, 0);
        let back = draftcraft_dstv::read_nc1(&text).expect("reads back");
        assert_eq!(back.header.piece, "P7");
        assert_eq!(back.holes.len(), 1, "the circle outside the plate is not a hole");
        let plate = draftcraft_dstv::Plate::new(&back, None).expect("a plate");
        assert!((plate.thickness - 12.0).abs() < 1e-9);
        let area = 300.0 * 150.0 - std::f64::consts::PI * 11.0 * 11.0;
        assert!((plate.area() - area).abs() < 0.5, "{} vs {area}", plate.area());
        // Moved to 0,0.
        assert_eq!(plate.holes.first().map(|(p, _)| (p.x, p.y)), Some((50.0, 50.0)));
        // Chosen by its handle, the same plate.
        assert!(write_plate(&d, Some(h), 12.0, &info).is_ok());
        // No outline, or no thickness: errors, not crashes.
        assert!(write_plate(&Drawing::new_metric(), None, 12.0, &info).is_err());
        assert!(write_plate(&d, None, 0.0, &info).is_err());
        assert!(write_plate(&d, None, f64::NAN, &info).is_err());
    }

    /// A rounded corner (a bulge) is written as the arc's radius on the corner it leaves, and a
    /// cut-out drawn clockwise is written as the files write it.
    #[test]
    fn arcs_and_cutouts_write_as_the_files_write_them() {
        let mut d = Drawing::new_metric();
        d.header.set_i64("INSUNITS", 4);
        let mut vs: Vec<PolyVertex> =
            [(0.0, 0.0), (90.0, 0.0), (100.0, 10.0), (100.0, 100.0), (0.0, 100.0)].iter().map(|(x, y)| PolyVertex::new(Vec2::new(*x, *y))).collect();
        // A quarter circle from (90,0) to (100,10), counter-clockwise: bulge tan(90°/4).
        if let Some(v) = vs.get_mut(1) {
            v.bulge = (std::f64::consts::FRAC_PI_2 / 4.0).tan();
        }
        let h = d.new_handle();
        d.model.push(Entity::new(
            h,
            EntityKind::LwPolyline(draftcraft_doc::LwPolyline { vertices: vs, closed: true, const_width: 0.0, elevation: 0.0, plinegen: false }),
        ));
        let hole: Vec<PolyVertex> =
            [(40.0, 40.0), (40.0, 60.0), (60.0, 60.0), (60.0, 40.0)].iter().map(|(x, y)| PolyVertex::new(Vec2::new(*x, *y))).collect();
        let c = d.new_handle();
        d.model.push(Entity::new(
            c,
            EntityKind::LwPolyline(draftcraft_doc::LwPolyline { vertices: hole, closed: true, const_width: 0.0, elevation: 0.0, plinegen: false }),
        ));
        let (text, _) = write_plate(&d, Some(h), 10.0, &PlateInfo::default()).expect("writes");
        let part = draftcraft_dstv::read_nc1(&text).expect("reads");
        let plate = draftcraft_dstv::Plate::new(&part, None).expect("a plate");
        assert_eq!(plate.cutouts.len(), 1, "{:?}", plate.losses);
        let want = 10_000.0 - 100.0 * (1.0 - std::f64::consts::FRAC_PI_4) - 400.0;
        assert!((plate.area() - want).abs() < 0.05, "{} vs {want}", plate.area());
    }

    fn closed(vs: &[(f64, f64, f64)]) -> EntityKind {
        let vertices = vs.iter().map(|(x, y, bulge)| PolyVertex { bulge: *bulge, ..PolyVertex::new(Vec2::new(*x, *y)) }).collect();
        EntityKind::LwPolyline(draftcraft_doc::LwPolyline { vertices, closed: true, const_width: 0.0, elevation: 0.0, plinegen: false })
    }

    fn drawn(kinds: Vec<EntityKind>) -> (Nc1Part, usize) {
        let mut d = Drawing::new_metric();
        d.header.set_i64("INSUNITS", 4);
        for k in kinds {
            let h = d.new_handle();
            d.model.push(Entity::new(h, k));
        }
        let (text, skipped) = write_plate(&d, None, 10.0, &PlateInfo::default()).expect("writes");
        (draftcraft_dstv::read_nc1(&text).expect("reads"), skipped)
    }

    /// The files round to 0.01 mm. A half circle whose radius that rounds up must not come out
    /// shallower, in whatever program reads the file: no arc of it is wide enough for that.
    #[test]
    fn half_circles_survive_the_rounding_of_the_file() {
        // A plate with a slot 14.29 wide (radius 7.145).
        let (part, _) = drawn(vec![
            closed(&[(0.0, 0.0, 0.0), (100.0, 0.0, 0.0), (100.0, 50.0, 0.0), (0.0, 50.0, 0.0)]),
            closed(&[(45.0, 17.855, 0.0), (55.0, 17.855, 1.0), (55.0, 32.145, 0.0), (45.0, 32.145, 1.0)]),
        ]);
        for c in part.outlines.iter().chain(&part.cutouts) {
            for w in c.points.windows(2) {
                let r = w[0].radius.as_ref().map_or(0.0, |r| r.value.abs());
                let chord = (w[1].x.value - w[0].x.value).hypot(w[1].y.value - w[0].y.value);
                assert!(r == 0.0 || chord < 1.75 * r, "an arc of radius {r} over {chord}");
            }
        }
        let area = draftcraft_dstv::Plate::new(&part, None).expect("a plate").area();
        let want = 5_000.0 - (std::f64::consts::PI * 7.145 * 7.145 + 142.9);
        assert!((area - want).abs() < 0.5, "{area} vs {want}");
    }

    /// A plate with round ends: its holes at the middle of the ends are on it, and its lower left
    /// corner is where the ends reach, not where they start.
    #[test]
    fn holes_in_a_round_end_are_on_the_plate() {
        let hole = |x: f64, y: f64| EntityKind::Circle(draftcraft_doc::Circle { center: Vec3::new(x, y, 0.0), radius: 8.0 });
        let (part, skipped) = drawn(vec![
            closed(&[(0.0, 0.0, 0.0), (100.0, 0.0, 1.0), (100.0, 47.63, 0.0), (0.0, 47.63, 1.0)]),
            hole(0.0, 23.815),
            hole(100.0, 23.815),
            hole(110.0, 23.815),
            hole(-10.0, 30.0),
        ]);
        assert_eq!((part.holes.len(), skipped), (4, 0));
        let low = part.outlines.iter().flat_map(|c| &c.points).map(|p| p.x.value).fold(f64::MAX, f64::min);
        assert!(low.abs() < 0.02, "the plate starts at {low}");
        assert!((part.header.length.as_ref().map_or(0.0, |l| l.value) - 147.63).abs() < 0.02, "{:?}", part.header.length);
    }
}
