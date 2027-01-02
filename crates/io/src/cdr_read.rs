//! CDR → Drawing: CorelDRAW drawings (`.cdr`, versions 1 to 27) and exchange files (`.cmx`),
//! read by `craft-cdr` (storytold/craft-libs, its own pin in the workspace `Cargo.toml`).
//!
//! Every page is placed in model space, side by side from left to right with a gap between
//! them, each page's bottom-left corner on its own origin; the first page's is (0, 0). Lengths
//! are millimetres. Each CDR layer becomes a layer of the same name; master-page layers are
//! placed once, with the first page. Outlines become centre-line entities: straight runs an
//! `LWPOLYLINE`, Bézier runs a `SPLINE` with Bézier knots (so the curve is exact), ellipses an
//! `ELLIPSE` or `CIRCLE`. Artistic and paragraph text becomes `MTEXT`. An entity takes its
//! outline's colour, or its fill's when it has no outline.
//!
//! Not read (each named in a read note so nothing is left out silently): fills as areas,
//! bitmaps, guidelines, and what `craft-cdr` itself leaves out (its warnings).

use std::collections::HashSet;

use craft_cdr::model::{self as cdr, Geometry, Matrix, Object, Pt, Segment};
use draftcraft_color::{Color, Rgb};
use draftcraft_doc::{Circle, Common, Drawing, Ellipse, EntityKind, Layer, LwPolyline, MText, Space};
use draftcraft_geom::{PolyVertex, Spline, Vec2, Vec3};

use crate::{IoError, Result};

/// Millimetres per point (1/72 inch).
const MM_PER_PT: f64 = 25.4 / 72.0;
/// Space between pages placed side by side, in millimetres.
const PAGE_GAP: f64 = 20.0;
/// Entities per file.
const MAX_ENTITIES: usize = 1_000_000;
/// Vertices and control points retained across the whole file.
const MAX_TOTAL_VERTS: usize = 8_000_000;
/// Nested groups and clips.
const MAX_DEPTH: usize = 64;
/// Layers created.
const MAX_LAYERS: usize = 1024;
/// Page size used when neither the page nor the document gives one (A4, in points).
const A4_PT: (f64, f64) = (595.0, 842.0);

/// Is `bytes` a CorelDRAW drawing or exchange file, by its content?
pub fn looks_like_cdr(bytes: &[u8]) -> bool {
    craft_cdr::is_cdr(bytes) || craft_cdr::is_cmx(bytes)
}

/// Read a `.cdr` or `.cmx` file.
pub fn read(bytes: &[u8]) -> Result<Drawing> {
    let limits = craft_cdr::Limits::default();
    let src = if craft_cdr::is_cmx(bytes) { craft_cdr::read_cmx(bytes, limits) } else { craft_cdr::read(bytes, limits) }
        .map_err(|e| IoError::Format(format!("CDR: {e}")))?;
    let mut r = Reader::new();
    r.drawing(&src)?;
    Ok(r.out)
}

#[derive(Default)]
struct LeftOut {
    fills: usize,
    bitmaps: usize,
    guides: usize,
    hidden: usize,
}

struct Reader {
    out: Drawing,
    layers: HashSet<String>,
    layer: String,
    /// Page coordinates (points, from the page centre, y up) → model space (mm).
    to_model: Matrix,
    entities: usize,
    verts_left: usize,
    left: LeftOut,
}

impl Reader {
    fn new() -> Reader {
        Reader {
            out: Drawing::default(),
            layers: HashSet::from(["0".to_string()]),
            layer: "0".into(),
            to_model: Matrix::IDENTITY,
            entities: 0,
            verts_left: MAX_TOTAL_VERTS,
            left: LeftOut::default(),
        }
    }

    fn drawing(&mut self, src: &cdr::Drawing) -> Result<()> {
        let mut x = 0.0;
        for (i, page) in src.pages.iter().enumerate() {
            let (w, h) = page.size.or(src.page_size).filter(|(w, h)| w.is_finite() && h.is_finite() && *w > 0.0 && *h > 0.0).unwrap_or(A4_PT);
            // The page centre goes to (x + w/2, h/2) in millimetres.
            self.to_model = Matrix([MM_PER_PT, 0.0, 0.0, MM_PER_PT, x + w * MM_PER_PT / 2.0, h * MM_PER_PT / 2.0]);
            if i == 0 {
                for layer in &src.master {
                    self.layer(layer)?;
                }
            }
            for layer in &page.layers {
                self.layer(layer)?;
            }
            x += w * MM_PER_PT + PAGE_GAP;
        }
        if !src.guides.is_empty() {
            self.left.guides += src.guides.len();
        }
        self.notes(src);
        Ok(())
    }

    fn layer(&mut self, l: &cdr::Layer) -> Result<()> {
        self.left.guides += l.guides.len();
        if matches!(l.kind, cdr::LayerKind::Guides | cdr::LayerKind::Grid) {
            return Ok(());
        }
        if l.flags.hidden {
            self.left.hidden += l.objects.len();
            return Ok(());
        }
        self.set_layer(&l.name);
        for o in &l.objects {
            self.object(o, 0)?;
        }
        Ok(())
    }

    fn set_layer(&mut self, raw: &str) {
        let name = sanitize_layer(raw);
        if !self.layers.contains(&name) {
            if self.layers.len() >= MAX_LAYERS {
                return;
            }
            self.out.layers.push(Layer { name: name.clone(), ..Layer::default() });
            self.layers.insert(name.clone());
        }
        self.layer = name;
    }

    fn object(&mut self, o: &Object, depth: usize) -> Result<()> {
        if depth > MAX_DEPTH {
            return Err(IoError::Format(format!("CDR: more than {MAX_DEPTH} nested groups")));
        }
        match o {
            Object::Shape(s) => self.shape(s),
            Object::Text(t) => self.text(t),
            Object::Image(i) => {
                if !i.flags.hidden {
                    self.left.bitmaps += 1;
                }
                Ok(())
            }
            Object::Group { objects, flags } => {
                if flags.hidden {
                    self.left.hidden += 1;
                    return Ok(());
                }
                for o in objects {
                    self.object(o, depth + 1)?;
                }
                Ok(())
            }
            Object::Clip { container, objects } => {
                self.shape(container)?;
                for o in objects {
                    self.object(o, depth + 1)?;
                }
                Ok(())
            }
        }
    }

    fn shape(&mut self, s: &cdr::Shape) -> Result<()> {
        if s.flags.hidden {
            self.left.hidden += 1;
            return Ok(());
        }
        if s.fill.is_some() {
            self.left.fills += 1;
        }
        let color = s.outline.as_ref().map(|o| &o.color).or(s.fill.as_ref()).map(color);
        let m = self.to_model.after(&s.matrix);
        match &s.geometry {
            Geometry::Ellipse { w, h } => self.ellipse(&m, *w, *h, color),
            Geometry::Rect { w, h, radii } => self.path(&m, &rect_path(*w, *h, radii), color),
            Geometry::Path(p) => self.path(&m, p, color),
        }
    }

    fn ellipse(&mut self, m: &Matrix, w: f64, h: f64, color: Option<Color>) -> Result<()> {
        if !(w.is_finite() && h.is_finite()) || w == 0.0 || h == 0.0 {
            return Ok(());
        }
        let c = vec(m.apply(Pt { x: w / 2.0, y: h / 2.0 }));
        let [a, b, cc, d, _, _] = m.0;
        // Conjugate semi-diameters, then the principal axes.
        let u = Vec2::new(a * w / 2.0, b * w / 2.0);
        let v = Vec2::new(cc * h / 2.0, d * h / 2.0);
        let t = 0.5 * (2.0 * (u.x * v.x + u.y * v.y)).atan2(u.x * u.x + u.y * u.y - v.x * v.x - v.y * v.y);
        let (st, ct) = t.sin_cos();
        let p = Vec2::new(u.x * ct + v.x * st, u.y * ct + v.y * st);
        let q = Vec2::new(-u.x * st + v.x * ct, -u.y * st + v.y * ct);
        let (lp, lq) = (p.x.hypot(p.y), q.x.hypot(q.y));
        let (major, minor) = if lp >= lq { (p, lq) } else { (q, lp) };
        let len = major.x.hypot(major.y);
        if !(len.is_finite() && len > 0.0) {
            return Ok(());
        }
        let kind = if (len - minor).abs() <= 1e-9 * len {
            EntityKind::Circle(Circle { center: v3(c), radius: len })
        } else {
            EntityKind::Ellipse(Ellipse { center: v3(c), major: v3(major), ratio: minor / len, start: 0.0, end: std::f64::consts::TAU })
        };
        self.add(kind, color)
    }

    fn path(&mut self, m: &Matrix, p: &cdr::Path, color: Option<Color>) -> Result<()> {
        for sp in &p.subpaths {
            let mut run: Vec<PolyVertex> = Vec::new();
            let mut ctrl: Vec<Vec2> = Vec::new();
            let mut cur = vec(m.apply(sp.start));
            let start = cur;
            let all_lines = sp.segments.iter().all(|s| matches!(s, Segment::Line(_)));
            for seg in &sp.segments {
                match seg {
                    Segment::Line(p) => {
                        self.flush_ctrl(&mut ctrl, color)?;
                        if run.is_empty() {
                            run.push(PolyVertex::new(cur));
                        }
                        cur = vec(m.apply(*p));
                        run.push(PolyVertex::new(cur));
                    }
                    Segment::Cubic(c1, c2, p) => {
                        self.flush_run(&mut run, false, color)?;
                        if ctrl.is_empty() {
                            ctrl.push(cur);
                        }
                        ctrl.push(vec(m.apply(*c1)));
                        ctrl.push(vec(m.apply(*c2)));
                        cur = vec(m.apply(*p));
                        ctrl.push(cur);
                    }
                }
            }
            if sp.closed && !all_lines && cur.dist(start) > 1e-9 {
                // Close a curved subpath with a line back to its start.
                self.flush_ctrl(&mut ctrl, color)?;
                run.push(PolyVertex::new(cur));
                run.push(PolyVertex::new(start));
            }
            // A closed all-line subpath may repeat its start point at the end.
            if sp.closed && all_lines && run.len() > 2 && run.last().is_some_and(|v| v.p.dist(start) <= 1e-9) {
                run.pop();
            }
            self.flush_run(&mut run, sp.closed && all_lines, color)?;
            self.flush_ctrl(&mut ctrl, color)?;
        }
        Ok(())
    }

    fn flush_run(&mut self, run: &mut Vec<PolyVertex>, closed: bool, color: Option<Color>) -> Result<()> {
        if run.len() >= 2 {
            let vertices = std::mem::take(run);
            self.add(EntityKind::LwPolyline(LwPolyline { vertices, closed, const_width: 0.0, elevation: 0.0, plinegen: false }), color)?;
        } else {
            run.clear();
        }
        Ok(())
    }

    /// A chain of cubic Béziers (`3n + 1` points) as one exact cubic spline: every interior knot
    /// has multiplicity 3.
    fn flush_ctrl(&mut self, ctrl: &mut Vec<Vec2>, color: Option<Color>) -> Result<()> {
        if ctrl.len() >= 4 {
            let control = std::mem::take(ctrl);
            let segs = (control.len() - 1) / 3;
            let mut knots = vec![0.0; 4];
            for k in 1..segs {
                let k = k as f64;
                knots.extend([k, k, k]);
            }
            knots.extend([segs as f64; 4]);
            let mut spline = Spline::from_control(control, 3);
            spline.knots = knots;
            self.add(EntityKind::Spline(spline), color)?;
        } else {
            ctrl.clear();
        }
        Ok(())
    }

    fn text(&mut self, t: &cdr::Text) -> Result<()> {
        if t.flags.hidden {
            self.left.hidden += 1;
            return Ok(());
        }
        let m = self.to_model.after(&t.matrix);
        let first = t.paragraphs.iter().flat_map(|p| p.runs.iter()).next();
        let size_pt = first.and_then(|r| r.size).filter(|s| s.is_finite() && *s > 0.0).unwrap_or(12.0);
        let [a, b, c, d, _, _] = m.0;
        let scale = (a * d - b * c).abs().sqrt();
        let height = size_pt * scale * 0.7; // cap height of a typical face, from the em size
        if !(height.is_finite() && height > 0.0) {
            return Ok(());
        }
        let rotation = b.atan2(a);
        let mut contents = String::new();
        for (i, p) in t.paragraphs.iter().enumerate() {
            if i > 0 {
                contents.push_str("\\P");
            }
            for r in &p.runs {
                contents.push_str(&escape_mtext(&r.text));
            }
        }
        if contents.trim().is_empty() {
            return Ok(());
        }
        let align = t.paragraphs.first().map(|p| p.align).unwrap_or_default();
        let (insert, width, attach) = match t.frame {
            // Paragraph text: the frame's top-left corner, wrapped at its width.
            Some((w, _)) => (vec(m.apply(Pt { x: 0.0, y: 0.0 })), w.abs() * scale, top_attach(align)),
            // Artistic text: the first baseline passes through the origin.
            None => (vec(m.apply(Pt { x: 0.0, y: 0.0 })), 0.0, bottom_attach(align)),
        };
        let mt = MText {
            insert: v3(insert),
            height,
            width,
            attach,
            rotation,
            style: "Standard".into(),
            contents,
            line_spacing: 1.0,
            line_spacing_exact: false,
            columns: None,
            background: None,
        };
        let color = first.and_then(|r| r.fill.as_ref().or(r.outline.as_ref().map(|o| &o.color))).map(color);
        self.add(EntityKind::MText(mt), color)
    }

    fn add(&mut self, kind: EntityKind, color: Option<Color>) -> Result<()> {
        self.entities += 1;
        if self.entities > MAX_ENTITIES {
            return Err(IoError::Format(format!("CDR: more than {MAX_ENTITIES} objects")));
        }
        let verts = match &kind {
            EntityKind::LwPolyline(p) => p.vertices.len(),
            EntityKind::Spline(s) => s.control.len(),
            _ => 1,
        };
        self.verts_left = self.verts_left.checked_sub(verts).ok_or_else(|| IoError::Format("CDR: too much geometry".into()))?;
        let common = Common { layer: self.layer.clone(), color: color.unwrap_or_default(), ..Common::default() };
        self.out.add(&Space::Model, common, kind).map(|_| ()).map_err(|e| IoError::Format(format!("CDR: {e}")))
    }

    fn notes(&mut self, src: &cdr::Drawing) {
        let mut list = Vec::new();
        let l = &self.left;
        if l.fills > 0 {
            list.push(format!("fills of {} shapes (their outlines are read)", l.fills));
        }
        if l.bitmaps > 0 {
            list.push(format!("{} bitmaps", l.bitmaps));
        }
        if l.guides > 0 {
            list.push(format!("{} guidelines", l.guides));
        }
        if l.hidden > 0 {
            list.push(format!("{} hidden objects", l.hidden));
        }
        let lo = &src.left_out;
        if lo.objects() > 0 {
            list.push(format!(
                "{} objects the CDR reader doesn't read ({} text, {} bitmaps, {} blends/contours, {} other)",
                lo.objects(),
                lo.text,
                lo.bitmaps,
                lo.linked_groups,
                lo.other
            ));
        }
        for w in &src.warnings {
            let what = match w {
                cdr::Warning::UnsupportedObjects => "some objects and text formatting",
                cdr::Warning::UnsupportedFills => "fountain, pattern and texture fills",
                cdr::Warning::UnknownColors => "colours in models not read (shown black)",
                cdr::Warning::SpotLooks => "spot colours with no stored look (shown black)",
                cdr::Warning::Arrowheads => "outline arrowheads",
                cdr::Warning::Envelopes => "envelopes",
                cdr::Warning::Lenses => "lenses and transparency",
                cdr::Warning::TooDeep => "content past the reader's limits",
                cdr::Warning::Damaged => "damaged records",
            };
            list.push(what.to_string());
        }
        if !list.is_empty() {
            self.out.read_notes.push(format!("CDR: DraftCraft doesn't read these yet, so they were left out: {}", list.join(", ")));
        }
    }
}

fn vec(p: Pt) -> Vec2 {
    Vec2::new(p.x, p.y)
}

fn v3(p: Vec2) -> Vec3 {
    Vec3::new(p.x, p.y, 0.0)
}

fn unit(v: f32) -> u8 {
    if v.is_finite() { (v.clamp(0.0, 1.0) * 255.0).round() as u8 } else { 0 }
}

fn color(c: &cdr::Color) -> Color {
    let rgb = match c {
        cdr::Color::Rgb([r, g, b]) => [*r, *g, *b],
        cdr::Color::Cmyk([c, m, y, k]) => [(1.0 - c) * (1.0 - k), (1.0 - m) * (1.0 - k), (1.0 - y) * (1.0 - k)],
        cdr::Color::Gray(ink) => [1.0 - ink; 3],
        cdr::Color::Registration => [0.0; 3],
        cdr::Color::Spot { look, tint, .. } => {
            let full = look.unwrap_or([0.0; 3]);
            full.map(|v| 1.0 - (1.0 - v) * tint.clamp(0.0, 1.0))
        }
    };
    Color::True(Rgb(unit(rgb[0]), unit(rgb[1]), unit(rgb[2])))
}

/// A rectangle as a path, rounded corners as quarter-ellipse Béziers.
fn rect_path(w: f64, h: f64, radii: &[f64; 4]) -> cdr::Path {
    const K: f64 = 0.552_284_749_830_793_6;
    let lim = w.abs().min(h.abs()) / 2.0;
    // Counterclockwise from (w, 0), the order `radii` lists them in.
    let c = [Pt { x: w, y: 0.0 }, Pt { x: w, y: h }, Pt { x: 0.0, y: h }, Pt { x: 0.0, y: 0.0 }];
    let toward = |from: Pt, to: Pt, d: f64| {
        let (dx, dy) = (to.x - from.x, to.y - from.y);
        let len = dx.hypot(dy);
        if len > 0.0 { Pt { x: from.x + dx / len * d, y: from.y + dy / len * d } } else { from }
    };
    let mut start = None;
    let mut segments = Vec::new();
    for i in 0..4 {
        let (Some(ci), Some(prev), Some(next)) = (c.get(i), c.get((i + 3) % 4), c.get((i + 1) % 4)) else { continue };
        let r = radii.get(i).copied().filter(|r| r.is_finite()).map_or(0.0, |r| r.abs().min(lim));
        let a = toward(*ci, *prev, r);
        let b = toward(*ci, *next, r);
        match start {
            None => start = Some(a),
            Some(_) => segments.push(Segment::Line(a)),
        }
        if r > 0.0 {
            let c1 = Pt { x: a.x + (ci.x - a.x) * K, y: a.y + (ci.y - a.y) * K };
            let c2 = Pt { x: b.x + (ci.x - b.x) * K, y: b.y + (ci.y - b.y) * K };
            segments.push(Segment::Cubic(c1, c2, b));
        }
    }
    let start = start.unwrap_or(Pt { x: 0.0, y: 0.0 });
    cdr::Path { subpaths: vec![cdr::SubPath { start, segments, closed: true }] }
}

fn top_attach(a: cdr::Align) -> u8 {
    match a {
        cdr::Align::Center => 2,
        cdr::Align::Right => 3,
        _ => 1,
    }
}

fn bottom_attach(a: cdr::Align) -> u8 {
    match a {
        cdr::Align::Center => 8,
        cdr::Align::Right => 9,
        _ => 7,
    }
}

fn escape_mtext(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '{' => out.push_str("\\{"),
            '}' => out.push_str("\\}"),
            '\n' => out.push_str("\\P"),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

fn sanitize_layer(raw: &str) -> String {
    let cleaned: String =
        raw.trim().chars().map(|c| if c.is_alphanumeric() || matches!(c, '-' | '_' | '$' | ' ') { c } else { '_' }).take(128).collect();
    let cleaned = cleaned.trim_matches(|c| c == '_' || c == ' ').to_string();
    if cleaned.is_empty() { "CDR".into() } else { cleaned }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sample_file_reads_for_every_version() {
        for v in [300u16, 700, 1100, 1300, 1600, 2000, 2400] {
            let bytes = craft_cdr::synth::sample_file(v, v >= 1000);
            assert!(looks_like_cdr(&bytes), "version {v}");
            let d = read(&bytes).unwrap_or_else(|e| panic!("version {v}: {e}"));
            assert!(d.model.iter().count() > 0, "version {v} read nothing");
        }
    }

    #[test]
    fn the_cmx_sample_reads() {
        let bytes = craft_cdr::synth_cmx::sample();
        assert!(looks_like_cdr(&bytes));
        assert!(read(&bytes).is_ok());
    }

    #[test]
    fn junk_is_refused_without_panicking() {
        assert!(read(b"RIFF\0\0\0\0CDR").is_err());
        let mut bytes = craft_cdr::synth::sample_file(1300, false);
        for i in (0..bytes.len()).step_by(7) {
            if let Some(b) = bytes.get_mut(i) {
                *b ^= 0x5a;
            }
        }
        let _ = read(&bytes);
    }

    #[test]
    fn a_bezier_chain_becomes_an_exact_spline() {
        let mut r = Reader::new();
        let p = |x, y| Pt { x, y };
        let path = cdr::Path {
            subpaths: vec![cdr::SubPath {
                start: p(0.0, 0.0),
                segments: vec![Segment::Cubic(p(0.0, 1.0), p(1.0, 1.0), p(1.0, 0.0)), Segment::Cubic(p(1.0, -1.0), p(2.0, -1.0), p(2.0, 0.0))],
                closed: false,
            }],
        };
        r.path(&Matrix::IDENTITY, &path, None).unwrap();
        let s = r.out.model.iter().find_map(|e| if let EntityKind::Spline(s) = &e.kind { Some(s.clone()) } else { None }).unwrap();
        assert_eq!(s.knots, vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 2.0, 2.0, 2.0, 2.0]);
        assert_eq!(s.control.len(), 7);
    }

    #[test]
    fn a_turned_ellipse_keeps_its_axes() {
        let mut r = Reader::new();
        let (s, c) = (0.5f64.sin(), 0.5f64.cos());
        r.ellipse(&Matrix([c, s, -s, c, 0.0, 0.0]), 20.0, 10.0, None).unwrap();
        let e = r.out.model.iter().find_map(|e| if let EntityKind::Ellipse(e) = &e.kind { Some(e.clone()) } else { None }).unwrap();
        assert!((e.major.x.hypot(e.major.y) - 10.0).abs() < 1e-9);
        assert!((e.ratio - 0.5).abs() < 1e-9);
    }
}
