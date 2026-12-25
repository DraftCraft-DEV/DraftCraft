//! A plate drawn flat, and a part, written as an NC1 file.

use draftcraft_dstv::nc1::{Nc1Block, Nc1Contour, Nc1Face, Nc1Header, Nc1Hole, Nc1Num, Nc1Part, Nc1Point};
use draftcraft_dstv::plate::{Corner, MAX_THICKNESS, P, contour_area, narrow_arcs, polygon};
use draftcraft_dstv::{PathKind, Plate, Section, marks, member, read_nc1_bytes, with_header, write_nc1};
use draftcraft_geom::{PolyVertex, Vec2, point_in_polygon};

use super::{ETCH, Field, Found, KeptNc1, OUTSIDE, PUNCH, Part, TEXT, block_mm, flat_objects, nc1_of, part_of, same_kind, solid_check};
use crate::{Block, Drawing, Entity, EntityKind, Handle};

/// Most objects looked at when writing a plate.
const MAX_WRITE: usize = 500_000;
/// Ends this close (mm) meet, which is as fine as an NC1 file says a point.
pub const JOIN_MM: f64 = 0.01;

/// A plate as it is drawn, in mm, moved so that its lower left corner is at 0,0.
#[derive(Clone, Debug, Default)]
pub struct PlateShape {
    pub outline: Vec<Corner>,
    pub cutouts: Vec<Vec<Corner>>,
    /// Centre and diameter.
    pub holes: Vec<(P, f64)>,
    /// Etched and punched paths; one of a single point is a mark.
    pub paths: Vec<(PathKind, Vec<Corner>)>,
    /// Position, angle in degrees, height and the text.
    pub texts: Vec<(P, f64, f64, String)>,
    /// Objects of the plate that none of these say.
    pub skipped: usize,
}

/// The area a closed polyline or a circle encloses.
pub(super) fn closed_area(k: &EntityKind) -> Option<f64> {
    match k {
        EntityKind::Circle(c) => Some(std::f64::consts::PI * c.radius * c.radius),
        k => closed(k, 1.0).map(|c| contour_area(&c).abs()),
    }
    .filter(|a| a.is_finite())
}

/// Whether an object is etched, punched or a marking text, by its layer.
pub(super) fn marked(e: &Entity) -> bool {
    [ETCH, PUNCH, TEXT].iter().any(|l| e.common.layer.eq_ignore_ascii_case(l))
}

/// Whether a line, an arc or an open polyline that isn't marked reaches outside the outline `poly`
/// (in mm, its arcs cut into short pieces) by more than a hundredth of the outline's size. Then the
/// contour is likely a hole, and the lines the plate's outline with a gap in it.
fn stray(e: &Entity, poly: &[Vec2], mm: f64) -> bool {
    let size = poly.first().map_or(0.0, |a| poly.iter().map(|p| p.dist(*a)).fold(0.0, f64::max));
    let out = |p: P| !point_in_polygon(poly, Vec2::new(p.x, p.y)) && !near_edge(poly, p, size * 0.01);
    let open = match &e.kind {
        EntityKind::Line(_) | EntityKind::Arc(_) => true,
        EntityKind::LwPolyline(p) => !p.closed,
        _ => false,
    };
    open && !marked(e) && open_path(&e.kind, mm).is_some_and(|c| c.iter().any(|k| out(k.p)))
}

/// What is wrong with the outline of a plate drawn by `objects`: nothing closed among its lines, or
/// lines outside the largest closed contour, which then is not the outline. None for a part that
/// holds a solid, or no lines.
pub fn outline_problem(objects: &[Entity]) -> Option<String> {
    if objects.iter().any(|e| solid_check(&e.kind).is_some()) {
        return None;
    }
    let outline = super::outline_index(objects).and_then(|i| objects.get(i)).and_then(|e| closed(&e.kind, 1.0).or_else(|| round(&e.kind, 1.0)));
    let Some(outline) = outline else {
        let loose = objects.iter().any(|e| !marked(e) && open_path(&e.kind, 1.0).is_some());
        return loose.then(|| "it has no closed outline".to_string());
    };
    let poly: Vec<Vec2> = polygon(&outline).iter().map(|p| Vec2::new(p.x, p.y)).collect();
    match objects.iter().filter(|e| stray(e, &poly, 1.0)).count() {
        0 => None,
        n => Some(format!("{n} of its lines and arcs lie outside its largest closed contour")),
    }
}

fn closed(k: &EntityKind, mm: f64) -> Option<Vec<Corner>> {
    match k {
        EntityKind::LwPolyline(p) if p.closed && p.vertices.len() >= 2 => Some(corners(&p.vertices, true, mm)),
        _ => None,
    }
}

/// A circle as two half circles, for a round plate's outline.
fn round(k: &EntityKind, mm: f64) -> Option<Vec<Corner>> {
    match k {
        EntityKind::Circle(c) if c.radius.is_finite() && c.radius > 0.0 => {
            let r = c.radius * mm;
            Some([-r, r].iter().map(|dx| Corner { p: P { x: c.center.x * mm + dx, y: c.center.y * mm }, r }).collect())
        }
        _ => None,
    }
}

/// The plate drawn by `objects` (`mm` millimetres in one of their units). Its outline is the object
/// `outline`, else the largest closed polyline. The closed polylines inside it are cut-outs, the
/// circles inside it holes, and what lies on the etch, punch and text layers is marked. `whole`:
/// the objects are one part's, so its outline is on [`OUTSIDE`] when anything is, and may be a
/// circle, and what lies outside it counts as skipped.
pub fn plate_shape(objects: &[&Entity], outline: Option<Handle>, mm: f64, whole: bool) -> Result<PlateShape, String> {
    let objects = objects.get(..MAX_WRITE).unwrap_or(objects);
    let contour = |e: &Entity| closed(&e.kind, mm).or_else(|| whole.then(|| round(&e.kind, mm)).flatten()).filter(|c| contour_area(c).abs() > 0.0);
    let largest = |only: &dyn Fn(&Entity) -> bool| {
        objects
            .iter()
            .copied()
            .filter(|e| !marked(e) && only(e))
            .filter_map(|e| contour(e).map(|c| (e.handle, contour_area(&c).abs(), c)))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(h, _, c)| (h, c))
    };
    let (handle, outer) = match outline {
        Some(h) => objects
            .iter()
            .copied()
            .find(|e| e.handle == h)
            .and_then(|e| closed(&e.kind, mm).or_else(|| round(&e.kind, mm)))
            .map(|c| (h, c))
            .ok_or("NC1: the plate's outline must be a closed polyline")?,
        None => whole
            .then(|| largest(&|e| e.common.layer.eq_ignore_ascii_case(OUTSIDE)))
            .flatten()
            .or_else(|| largest(&|_| true))
            .ok_or("NC1: draw the plate's outline as a closed polyline")?,
    };
    let poly: Vec<Vec2> = polygon(&outer).iter().map(|p| Vec2::new(p.x, p.y)).collect();
    if poly.iter().any(|p| !(p.x.is_finite() && p.y.is_finite())) {
        return Err("NC1: the plate's outline has a point that is not a number".into());
    }
    if whole {
        // Then the largest closed contour is a hole of the plate, not its outline.
        let strays = objects.iter().filter(|e| stray(e, &poly, mm)).count();
        if strays > 0 {
            return Err(format!(
                "NC1: {strays} lines or arcs of the part lie outside its outline, so the outline isn't closed or they aren't the plate's"
            ));
        }
    }
    let min = poly.iter().fold(Vec2::new(f64::MAX, f64::MAX), |lo, p| Vec2::new(lo.x.min(p.x), lo.y.min(p.y)));
    let inside = |p: P| point_in_polygon(&poly, Vec2::new(p.x, p.y));
    let place = |p: P| P { x: p.x - min.x, y: p.y - min.y };
    let placed = |c: Vec<Corner>| -> Vec<Corner> { c.into_iter().map(|k| Corner { p: place(k.p), r: k.r }).collect() };
    let at = |v: draftcraft_geom::Vec3| P { x: v.x * mm, y: v.y * mm };
    let mut out = PlateShape { outline: placed(outer), ..PlateShape::default() };
    for e in objects.iter().copied() {
        if e.handle == handle {
            continue;
        }
        let layer = |l: &str| e.common.layer.eq_ignore_ascii_case(l);
        let kind = if layer(PUNCH) { PathKind::Punch } else { PathKind::Etch };
        let path = |c: Vec<Corner>| if c.iter().all(|k| inside(k.p) || on_edge(&poly, k.p)) { Some(placed(c)) } else { None };
        // What was drawn, and whether it lies on the plate.
        let (known, on_plate) = match &e.kind {
            EntityKind::Text(t) if marked(e) => {
                let p = at(t.insert);
                let on = inside(p) && !t.value.trim().is_empty();
                if on {
                    out.texts.push((place(p), t.rotation.to_degrees().rem_euclid(360.0), t.height * mm, t.value.clone()));
                }
                (true, on)
            }
            EntityKind::Point(p) if marked(e) => {
                let p = at(p.p);
                if inside(p) {
                    out.paths.push((kind, vec![Corner { p: place(p), r: 0.0 }]));
                }
                (true, inside(p))
            }
            k if marked(e) => match open_path(k, mm).map(path) {
                Some(Some(c)) => {
                    out.paths.push((kind, c));
                    (true, true)
                }
                Some(None) => (true, false),
                None => (false, true),
            },
            EntityKind::Circle(c) => {
                let p = at(c.center);
                if inside(p) {
                    out.holes.push((place(p), 2.0 * c.radius * mm));
                }
                (true, inside(p))
            }
            k => match closed(k, mm) {
                Some(c) => {
                    let on = c.iter().all(|k| inside(k.p));
                    if on {
                        out.cutouts.push(placed(c));
                    }
                    (true, on)
                }
                None => {
                    let b = crate::entity_bounds(&Drawing::default(), e, 0);
                    let p = |v: Vec2| P { x: v.x * mm, y: v.y * mm };
                    // An open polyline beside a plate drawn in model space is not the plate's.
                    (false, inside(p(b.min)) && inside(p(b.max)) && (whole || !matches!(k, EntityKind::LwPolyline(_))))
                }
            },
        };
        if (!known && on_plate) || (whole && !on_plate) {
            out.skipped += 1;
        }
    }
    Ok(out)
}

/// Whether a point is on the edge of a polygon, to within a hundredth of a millimetre.
fn on_edge(poly: &[Vec2], p: P) -> bool {
    near_edge(poly, p, 0.01)
}

fn near_edge(poly: &[Vec2], p: P, tol: f64) -> bool {
    let p = Vec2::new(p.x, p.y);
    (0..poly.len()).any(|i| {
        let (Some(a), Some(b)) = (poly.get(i), poly.get((i + 1) % poly.len())) else { return false };
        let ab = *b - *a;
        let len2 = ab.dot(ab);
        let t = if len2 > 0.0 { ((p - *a).dot(ab) / len2).clamp(0.0, 1.0) } else { 0.0 };
        p.dist(*a + ab * t) <= tol
    })
}

/// An etched or punched line, arc, circle or polyline as a path of corners.
fn open_path(k: &EntityKind, mm: f64) -> Option<Vec<Corner>> {
    let v = |p: Vec2, bulge: f64| PolyVertex { bulge, ..PolyVertex::new(p) };
    let (vertices, closed) = match k {
        EntityKind::Line(l) => (vec![v(l.a.xy(), 0.0), v(l.b.xy(), 0.0)], false),
        EntityKind::Arc(a) => {
            let sweep = (a.end - a.start).rem_euclid(std::f64::consts::TAU);
            let on = |t: f64| a.center.xy() + Vec2::from_angle(t) * a.radius;
            (vec![v(on(a.start), (sweep / 4.0).tan()), v(on(a.end), 0.0)], false)
        }
        EntityKind::Circle(c) => {
            let on = |dx: f64| c.center.xy() + Vec2::new(dx, 0.0);
            (vec![v(on(-c.radius), 1.0), v(on(c.radius), 1.0)], true)
        }
        EntityKind::LwPolyline(p) if p.vertices.len() >= 2 => (p.vertices.clone(), p.closed),
        _ => return None,
    };
    let mut c = corners(&vertices, closed, mm);
    if closed && let Some(first) = c.first().copied() {
        // A path is open: it ends where it began.
        c.push(Corner { r: 0.0, ..first });
    }
    c.iter().all(|k| k.p.x.is_finite() && k.p.y.is_finite()).then_some(c)
}

/// Polyline vertices as corners in mm, each with the signed radius of the arc that leaves it
/// (positive counter-clockwise). An arc of more than a half turn is cut in two at its middle: the
/// files give an arc by its radius alone, which a reader takes the shorter way round.
fn corners(vs: &[PolyVertex], closed: bool, mm: f64) -> Vec<Corner> {
    let n = vs.len();
    let mut out = Vec::with_capacity(n);
    let mut push = |p: Vec2, to: Vec2, bulge: f64| {
        let r = if bulge.is_finite() && bulge.abs() > 1e-9 {
            // The sine of half the arc's angle, from the bulge.
            let sin = 2.0 * bulge.abs() / (1.0 + bulge * bulge);
            (p.dist(to) * mm / (2.0 * sin)) * bulge.signum()
        } else {
            0.0
        };
        out.push(Corner { p: P { x: p.x * mm, y: p.y * mm }, r });
    };
    for (i, v) in vs.iter().enumerate() {
        let last = !closed && i + 1 == n;
        let Some(next) = vs.get((i + 1) % n) else { continue };
        if last {
            push(v.p, v.p, 0.0);
        } else if v.bulge.is_finite() && v.bulge.abs() > 1.0 + 1e-9 {
            // The arc's middle lies off the chord's middle by half the bulge times the chord, to
            // the right of the chord for a counter-clockwise arc.
            let (d, m) = (next.p - v.p, Vec2::new((v.p.x + next.p.x) / 2.0, (v.p.y + next.p.y) / 2.0));
            let mid = Vec2::new(m.x + v.bulge / 2.0 * d.y, m.y - v.bulge / 2.0 * d.x);
            let half = (v.bulge.atan() / 2.0).tan();
            push(v.p, mid, half);
            push(mid, next.p, half);
        } else {
            push(v.p, next.p, v.bulge);
        }
    }
    out
}

/// A number as the files hold it: hundredths of a millimetre.
fn num(v: f64) -> Nc1Num {
    // Never "-0".
    Nc1Num { value: (v * 100.0).round() / 100.0 + 0.0, suffix: String::new() }
}

impl PlateShape {
    /// The plate's size along X and Y.
    pub fn size(&self) -> (f64, f64) {
        draftcraft_dstv::plate::plate_extent(&self.outline)
    }

    /// The plate as an NC1 part of thickness `t` mm, with the header's texts and quantity.
    pub fn nc1(&self, header: &Nc1Header, t: f64) -> Result<Nc1Part, String> {
        if !(t.is_finite() && t > 0.0 && t <= MAX_THICKNESS) {
            return Err("NC1: the thickness must be more than 0 and at most 500 mm".to_string());
        }
        let point = |p: P, r: f64| Nc1Point { face: Some(Nc1Face::Front), x: num(p.x), y: num(p.y), radius: Some(num(r)), rest: Vec::new() };
        // The files run an outline counter-clockwise and a cut-out clockwise, and close each on
        // its first point.
        let contour = |c: &[Corner], ccw: bool| -> Nc1Contour {
            let mut c = c.to_vec();
            if (contour_area(&c) < 0.0) == ccw {
                c.reverse();
                let n = c.len();
                let radii: Vec<f64> = (0..n).map(|i| -c.get((i + 1) % n).map_or(0.0, |k| k.r)).collect();
                for (k, r) in c.iter_mut().zip(radii) {
                    k.r = r;
                }
            }
            let c = narrow_arcs(&c, true);
            let close = c.first().map(|k| point(k.p, 0.0));
            Nc1Contour { points: c.iter().map(|k| point(k.p, k.r)).chain(close).collect() }
        };
        let mut part = Nc1Part::default();
        part.outlines.push(contour(&self.outline, true));
        part.cutouts.extend(self.cutouts.iter().map(|c| contour(c, false)));
        part.holes.extend(self.holes.iter().map(|(p, d)| Nc1Hole {
            face: Some(Nc1Face::Front),
            x: num(p.x),
            y: num(p.y),
            diameter: num(*d),
            rest: vec![num(0.0)],
        }));
        for (kind, c) in &self.paths {
            let code = if *kind == PathKind::Punch { "PU" } else { "KO" };
            let lines = narrow_arcs(c, false)
                .iter()
                .map(|k| format!("  v  {:.2}  {:.2}  {:.2}", num(k.p.x).value, num(k.p.y).value, num(k.r).value))
                .collect();
            part.other.push(Nc1Block { code: code.into(), lines });
        }
        if !self.texts.is_empty() {
            let line = |(p, a, h, t): &(P, f64, f64, String)| {
                let t: String = t.split_whitespace().collect::<Vec<_>>().join(" ").chars().filter(|c| !c.is_control()).collect();
                format!("  v  {:.2}  {:.2}  {:.2}  {:.2}  {t}", num(p.x).value, num(p.y).value, num(*a).value, num(*h).value)
            };
            part.other.push(Nc1Block { code: "SI".into(), lines: self.texts.iter().map(line).collect() });
        }
        let (l, w) = self.size();
        let s = |v: &str| v.trim().to_string();
        part.header = Nc1Header {
            order: s(&header.order),
            drawing: s(&header.drawing),
            phase: s(&header.phase),
            piece: s(&header.piece),
            steel_grade: s(&header.steel_grade),
            quantity: header.quantity.clone().or(Some(Nc1Num { value: 1.0, suffix: String::new() })),
            profile: if header.profile.trim().is_empty() { format!("PL{}", num(t).value) } else { s(&header.profile) },
            code: "B".into(),
            length: Some(num(l)),
            height: Some(num(w)),
            flange_width: Some(num(t)),
            flange_thickness: Some(num(t)),
            web_thickness: Some(num(t)),
            radius: Some(num(0.0)),
            rest: Vec::new(),
        };
        Ok(part)
    }
}

// ---------------- a part ----------------

/// A part written as NC1.
#[derive(Clone, Debug, PartialEq)]
pub struct Nc1Written {
    pub bytes: Vec<u8>,
    /// It is the file the part came from, with at most its header lines changed; else it was made
    /// from the part's geometry.
    pub original: bool,
    /// Objects of the part that an NC1 file can't say.
    pub skipped: usize,
    /// Blocks of the file the part came from that the geometry doesn't hold, and so are not in a
    /// file made from it.
    pub left_out: Vec<String>,
}

/// A header's text as a part's field holds it.
fn fit(s: &str) -> String {
    s.trim().chars().filter(|c| !c.is_control()).take(draftcraft_part::MAX_TEXT).collect::<String>().trim().to_string()
}

fn header_quantity(h: &Nc1Header) -> i64 {
    h.quantity.as_ref().map(|q| q.value).filter(|q| q.fract() == 0.0 && *q >= 1.0 && *q <= draftcraft_part::MAX_COUNT as f64).map_or(1, |q| q as i64)
}

/// The part an NC1 header describes, and how many of it. `thickness` (mm) is the plate's. A header
/// without a piece mark leaves the mark empty.
pub fn part_from_header(h: &Nc1Header, thickness: Option<f64>) -> (Part, i64) {
    let part = Part {
        mark: fit(&h.piece),
        grade: fit(&h.steel_grade),
        thickness: thickness.filter(|t| t.is_finite() && *t > 0.0 && *t <= draftcraft_part::MAX_THICKNESS),
        order: fit(&h.order),
        drawing: fit(&h.drawing),
        phase: fit(&h.phase),
        profile: fit(&h.profile),
        code: fit(&h.code),
        ..Part::default()
    };
    (part, header_quantity(h))
}

/// The [`Part::extra`] field of a part whose file gave no mark: the mark is DraftCraft's, and is
/// not written back.
pub const UNMARKED: &str = "unmarked";

/// `h` with the fields of `part` that differ from what `h` says itself.
fn header_with(h: &Nc1Header, part: &Part, quantity: i64) -> Nc1Header {
    let (was, had) = part_from_header(h, None);
    let mut out = h.clone();
    let put = |new: &str, old: &str, slot: &mut String| {
        if new != old {
            *slot = new.to_string();
        }
    };
    if !part.extra.iter().any(|(n, v)| n == UNMARKED && *v == Field::Flag(true)) {
        put(&part.mark, &was.mark, &mut out.piece);
    }
    put(&part.grade, &was.grade, &mut out.steel_grade);
    put(&part.order, &was.order, &mut out.order);
    put(&part.drawing, &was.drawing, &mut out.drawing);
    put(&part.phase, &was.phase, &mut out.phase);
    put(&part.profile, &was.profile, &mut out.profile);
    if quantity != had || out.quantity.as_ref().is_some_and(|q| !q.value.is_finite()) {
        #[allow(clippy::cast_precision_loss)]
        let value = quantity.clamp(1, draftcraft_part::MAX_COUNT) as f64;
        out.quantity = Some(Nc1Num { value, suffix: String::new() });
    }
    out
}

/// The kept file while it still describes the part: read again, it draws the same objects on the
/// same layers, or the part's solid still measures what it did.
fn described(b: &Block, kept: &KeptNc1, file: &Nc1Part) -> bool {
    if kept.changed {
        return false;
    }
    if let Some(was) = &kept.solid {
        let mut objects = b.entities.iter();
        return objects.next().and_then(|e| solid_check(&e.kind)).is_some_and(|now| now.agrees(was)) && objects.next().is_none();
    }
    let Ok(m) = member(file, None, None) else { return false };
    let drawn = flat_objects(&m, &marks(file));
    drawn.len() == b.entities.len()
        && drawn.iter().zip(b.entities.iter()).all(|((layer, k), e)| e.common.layer.eq_ignore_ascii_case(layer) && same_kind(k, &e.kind))
}

/// The part `b` of `d` as an NC1 file asking for `quantity` of it.
pub fn part_nc1(d: &Drawing, b: &Block, quantity: i64) -> Result<Nc1Written, String> {
    let part = match part_of(b) {
        Some(Found::Read(p)) => p,
        Some(Found::Newer(_)) => return Err(format!("NC1: the part {} was made by a newer version of DraftCraft", b.name)),
        Some(Found::Damaged(e)) => return Err(format!("NC1: the part data of {} is damaged: {e}", b.name)),
        None => return Err(format!("NC1: the block {} is not a part", b.name)),
    };
    let kept = nc1_of(b).and_then(Found::read);
    let file = kept.as_ref().and_then(|k| read_nc1_bytes(&k.bytes).ok());
    let is_plate = |code: &str| code.trim().is_empty() || Section::of_code(code.trim()) == Some(Section::Plate);
    let file_thickness = file.as_ref().filter(|f| is_plate(&f.header.code)).and_then(|f| Plate::new(f, None).ok()).map(|p| p.thickness);
    let same_thickness = match (file_thickness, part.thickness) {
        (Some(a), Some(b)) => (a - b).abs() <= 1e-6,
        (Some(_), None) => false,
        (None, _) => true,
    };
    if let (Some(k), Some(f)) = (&kept, &file)
        && same_thickness
        && described(b, k, f)
    {
        let bytes = with_header(&k.bytes, &header_with(&f.header, &part, quantity))?;
        return Ok(Nc1Written { bytes, original: true, skipped: 0, left_out: Vec::new() });
    }
    if !is_plate(&part.code) {
        return Err(format!("NC1: the shape of {} was changed, and only plates can be written from their geometry", part.mark));
    }
    if b.entities.iter().any(|e| solid_check(&e.kind).is_some()) {
        return Err(format!("NC1: {} holds a 3D solid; a plate is written from its flat outline", part.mark));
    }
    let t = part.thickness.ok_or_else(|| format!("NC1: the part {} has no thickness; set it with PARTDATA", part.mark))?;
    let mm = block_mm(d, b);
    let mut objects: Vec<Entity> = b.entities.iter().take(MAX_WRITE).map(|e| (**e).clone()).collect();
    super::close_loose(&mut objects, JOIN_MM / mm);
    let shape = plate_shape(&objects.iter().collect::<Vec<_>>(), None, mm, true)
        .map_err(|e| format!("NC1: {}: {}", part.mark, e.trim_start_matches("NC1: ")))?;
    let mut header = header_with(&file.as_ref().map(|f| f.header.clone()).unwrap_or_default(), &part, quantity);
    // A profile name that says the old thickness goes with it.
    if !same_thickness && file.as_ref().is_some_and(|f| fit(&f.header.profile) == part.profile) {
        header.profile.clear();
    }
    let made = shape.nc1(&header, t)?;
    let mut left_out: Vec<String> =
        file.iter().flat_map(|f| &f.other).map(|o| o.code.clone()).filter(|c| !matches!(c.as_str(), "KO" | "PU" | "SI")).collect();
    left_out.sort();
    left_out.dedup();
    let text = write_nc1(&made);
    // What was written must read back as a plate.
    let back = read_nc1_bytes(text.as_bytes())?;
    Plate::new(&back, None).map_err(|e| format!("NC1: the plate of {} can't be written: {e}", part.mark))?;
    Ok(Nc1Written { bytes: text.into_bytes(), original: false, skipped: shape.skipped, left_out })
}
