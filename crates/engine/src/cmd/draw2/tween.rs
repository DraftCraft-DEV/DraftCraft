//! TWEEN (alias TWEENCURVES): curves evenly spaced between two curves, as Rhino's TweenCurves
//! makes them. Lines, arcs, circles, polylines (with arcs), ellipses and splines all become
//! NURBS curves (`draftcraft_geom::tween_splines`); two polylines with the same number of
//! vertices and no arcs give polylines instead, vertex by vertex.

use draftcraft_doc::{Handle, LwPolyline};
use draftcraft_geom::{
    DEFAULT_TWEEN_SAMPLES, Ellipse, MAX_TWEEN_CONTROL, MAX_TWEEN_OUTPUT, PolyVertex, Segment, TweenError, TweenMatch, check_tween_count,
    check_tween_samples, match_vertices, tween_splines,
};

use super::{
    Accept, EngineError, EntityKind, Input, Interactive, Polyline, Prompt, Result, Session, Spline, Step, TAU, Value, Vec2, bad, curves, json, number,
};

/// What TWEEN accepts, said when anything else is picked.
const PICK_CURVE: &str = "Select a line, arc, circle, ellipse, polyline or spline.";
/// The same object picked twice.
const PICK_TWO: &str = "Select two different curves.";
/// A preview is skipped when a curve has more control points than this, so the cursor stays
/// quick; the command itself takes up to `MAX_TWEEN_CONTROL`.
const MAX_PREVIEW_CONTROL: usize = 5_000;

/// How many tweens, and how they are matched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct TweenOpts {
    pub count: usize,
    pub how: TweenMatch,
    pub samples: usize,
}

impl Default for TweenOpts {
    fn default() -> Self {
        TweenOpts { count: 1, how: TweenMatch::Parameter, samples: DEFAULT_TWEEN_SAMPLES }
    }
}

fn tween_err(e: TweenError) -> EngineError {
    EngineError::Other(e.message().into())
}

/// A curve as a NURBS curve: lines, arcs, circles, polylines (with arcs), ellipses and splines.
fn as_spline(k: &EntityKind) -> Option<Spline> {
    let arc = |c: Vec2, r: f64, start: f64, sweep: f64| Spline::from_conic_arc(c, Vec2::X * r, Vec2::Y * r, start, sweep);
    match k {
        EntityKind::Line(l) => Some(Spline::from_line(l.a.xy(), l.b.xy(), 1)),
        EntityKind::Arc(a) => {
            let g = draftcraft_geom::Arc::new(a.center.xy(), a.radius, a.start, a.end);
            arc(g.center, g.radius, g.start, g.sweep())
        }
        EntityKind::Circle(c) => arc(c.center.xy(), c.radius, 0.0, TAU).map(|s| Spline { closed: true, ..s }),
        EntityKind::Ellipse(e) => {
            Spline::from_ellipse(&Ellipse { center: e.center.xy(), major: e.major.xy(), ratio: e.ratio, start: e.start, end: e.end })
        }
        EntityKind::LwPolyline(p) => {
            if p.vertices.len() > MAX_TWEEN_CONTROL {
                return None;
            }
            let pieces: Vec<Spline> = Polyline { vertices: p.vertices.clone(), closed: p.closed }
                .segments()
                .into_iter()
                .filter_map(|sg| match sg {
                    Segment::Line(l) => Some(Spline::from_line(l.a, l.b, 1)),
                    Segment::Arc { arc: a, ccw: true } => arc(a.center, a.radius, a.start, a.sweep()),
                    Segment::Arc { arc: a, ccw: false } => arc(a.center, a.radius, a.end, -a.sweep()),
                })
                .collect();
            Spline::concat(&pieces).map(|s| Spline { closed: p.closed, ..s })
        }
        EntityKind::Spline(s) => Some(s.clone()),
        _ => None,
    }
}

/// A polyline of straight segments only.
fn straight_polyline(k: &EntityKind) -> Option<&LwPolyline> {
    match k {
        EntityKind::LwPolyline(p) if p.vertices.iter().all(|v| v.bulge.abs() < 1e-12) => Some(p),
        _ => None,
    }
}

/// Polylines between two polylines of straight segments with the same number of vertices,
/// vertex by vertex (widths and elevation blended too); `None` for any other pair.
fn polyline_tweens(a: &EntityKind, b: &EntityKind, count: usize) -> Option<Vec<EntityKind>> {
    let (pa, pb) = (straight_polyline(a)?, straight_polyline(b)?);
    if pa.closed != pb.closed {
        return None;
    }
    let pts = |p: &LwPolyline| p.vertices.iter().map(|v| v.p).collect::<Vec<Vec2>>();
    let order = match_vertices(&pts(pa), &pts(pb), pa.closed)?;
    let lerp = |x: f64, y: f64, f: f64| x + (y - x) * f;
    Some(
        (1..=count)
            .map(|i| {
                let f = i as f64 / (count + 1) as f64;
                let vertices = pa
                    .vertices
                    .iter()
                    .zip(&order)
                    .filter_map(|(va, j)| {
                        let vb = pb.vertices.get(*j)?;
                        Some(PolyVertex {
                            p: va.p.lerp(vb.p, f),
                            bulge: 0.0,
                            start_width: lerp(va.start_width, vb.start_width, f),
                            end_width: lerp(va.end_width, vb.end_width, f),
                        })
                    })
                    .collect();
                EntityKind::LwPolyline(LwPolyline {
                    vertices,
                    closed: pa.closed,
                    const_width: lerp(pa.const_width, pb.const_width, f),
                    elevation: lerp(pa.elevation, pb.elevation, f),
                    plinegen: pa.plinegen,
                })
            })
            .collect(),
    )
}

/// The tween curves between two curves, as entities.
pub(super) fn tweens(a: &EntityKind, b: &EntityKind, o: TweenOpts) -> Result<Vec<EntityKind>> {
    check_tween_count(o.count).map_err(tween_err)?;
    // Polylines are measured before any tween is built: the vertex-by-vertex path writes
    // count x vertices points, and nothing caps a polyline's vertices on read.
    let too_big = |k: &EntityKind| match k {
        EntityKind::LwPolyline(p) => {
            let n = p.vertices.len();
            n > MAX_TWEEN_CONTROL || n.saturating_mul(o.count) > MAX_TWEEN_OUTPUT
        }
        _ => false,
    };
    if too_big(a) || too_big(b) {
        return Err(tween_err(TweenError::TooComplex));
    }
    if let Some(out) = polyline_tweens(a, b, o.count) {
        return Ok(out);
    }
    let sa = as_spline(a).ok_or_else(|| EngineError::Other(PICK_CURVE.into()))?;
    let sb = as_spline(b).ok_or_else(|| EngineError::Other(PICK_CURVE.into()))?;
    let out = tween_splines(&sa, &sb, o.count, o.how, o.samples).map_err(tween_err)?;
    let steps = (out.len() + 1) as f64;
    let height = |i: usize| sa.elevation + (sb.elevation - sa.elevation) * (i + 1) as f64 / steps;
    Ok(out.into_iter().enumerate().map(|(i, s)| EntityKind::Spline(Spline { elevation: height(i), ..s })).collect())
}

/// Adds the tweens between two objects; their handles, and the kind of object made.
fn add_tweens(s: &mut Session, h1: Handle, h2: Handle, o: TweenOpts) -> Result<(Vec<Handle>, &'static str)> {
    if h1 == h2 {
        return Err(EngineError::Other(PICK_TWO.into()));
    }
    let a = curves::entity(s, h1)?.kind;
    let b = curves::entity(s, h2)?.kind;
    let out = tweens(&a, &b, o)?;
    let kind = if out.iter().all(|k| matches!(k, EntityKind::LwPolyline(_))) && !out.is_empty() { "polyline" } else { "spline" };
    let hs = out.into_iter().map(|k| s.add_entity(k)).collect::<Result<Vec<_>>>()?;
    Ok((hs, kind))
}

/// A whole number from JSON, or `None` when it is not one (negative, fractional, text).
fn whole(p: &Value, key: &str) -> Option<std::result::Result<usize, ()>> {
    let v = p.get(key).filter(|v| !v.is_null())?;
    Some(v.as_u64().and_then(|n| usize::try_from(n).ok()).ok_or(()))
}

pub(super) fn run_tween(s: &mut Session, p: &Value) -> Result<Value> {
    let pair =
        p.get("handles").and_then(Value::as_array).map(|a| (a.first().and_then(curves::handle_value), a.get(1).and_then(curves::handle_value)));
    let (h1, h2) = match pair {
        Some((a, b)) => (a, b),
        None => (curves::handle_param(p, "h1"), curves::handle_param(p, "h2")),
    };
    let h1 = h1.ok_or_else(|| bad("tween", "`h1` and `h2` (or `handles: [first, second]`) are required"))?;
    let h2 = h2.ok_or_else(|| bad("tween", "`h1` and `h2` (or `handles: [first, second]`) are required"))?;
    let mut o = TweenOpts::default();
    if let Some(n) = whole(p, "count") {
        o.count = n.ok().and_then(|n| check_tween_count(n).ok()).ok_or_else(|| bad("tween", TweenError::Count.message()))?;
    }
    if let Some(m) = p.get("match").filter(|v| !v.is_null()) {
        o.how = m.as_str().and_then(TweenMatch::parse).ok_or_else(|| bad("tween", "`match` must be \"parameter\" or \"length\""))?;
    }
    if let Some(n) = whole(p, "samples") {
        o.samples = n.ok().and_then(|n| check_tween_samples(n).ok()).ok_or_else(|| bad("tween", TweenError::Samples.message()))?;
    }
    let (hs, kind) = add_tweens(s, h1, h2, o)?;
    Ok(
        json!({ "handles": hs.iter().map(|h| h.hex()).collect::<Vec<_>>(), "count": hs.len(), "type": kind, "match": o.how.name().to_ascii_lowercase() }),
    )
}

/// Which option TWEEN's prompt is asking for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Ask {
    #[default]
    Curve,
    Number,
    Match,
    Samples,
}

/// TWEEN's prompts: the first curve, the second curve (the tweens follow the cursor until it is
/// picked), and the Number, Match and Samples options at either.
#[derive(Default)]
pub(super) struct TweenM {
    first: Option<Handle>,
    opts: TweenOpts,
    ask: Ask,
}

/// A whole number typed at an option prompt.
fn typed_whole(t: &str) -> Option<usize> {
    let n = number(t)?;
    (n.is_finite() && n >= 0.0 && n.fract() == 0.0 && n <= 1e9).then_some(n as usize)
}

impl TweenM {
    fn option(&mut self, i: &Input) -> Result<Step> {
        let ask = std::mem::take(&mut self.ask);
        let text = match i {
            Input::Text(t) | Input::Keyword(t) => t.as_str(),
            _ => return Ok(Step::Continue),
        };
        match ask {
            Ask::Number => self.opts.count = typed_whole(text).and_then(|n| check_tween_count(n).ok()).ok_or_else(|| tween_err(TweenError::Count))?,
            Ask::Samples => {
                self.opts.samples = typed_whole(text).and_then(|n| check_tween_samples(n).ok()).ok_or_else(|| tween_err(TweenError::Samples))?;
            }
            Ask::Match => self.opts.how = TweenMatch::parse(text).unwrap_or(self.opts.how),
            Ask::Curve => {}
        }
        Ok(Step::Continue)
    }

    fn pick(&mut self, s: &mut Session, p: Vec2) -> Result<Step> {
        let h = curves::pick_at(s, p).ok_or_else(|| EngineError::Other("*Invalid selection*".into()))?;
        let k = curves::entity(s, h)?.kind;
        if as_spline(&k).is_none() {
            return Err(EngineError::Other(PICK_CURVE.into()));
        }
        match self.first {
            None => {
                self.first = Some(h);
                Ok(Step::Continue)
            }
            Some(h1) => {
                add_tweens(s, h1, h, self.opts)?;
                Ok(Step::Done)
            }
        }
    }
}

impl Interactive for TweenM {
    fn name(&self) -> &'static str {
        "TWEEN"
    }
    fn begin(&mut self, s: &mut Session) -> Result<Step> {
        s.set_selection(Vec::new());
        Ok(Step::Continue)
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        const OPTIONS: &[&str] = &["Number", "Match", "Samples"];
        match self.ask {
            Ask::Number => Prompt::new("Enter number of curves", Accept::NUMBER).default(self.opts.count.to_string()),
            Ask::Samples => Prompt::new("Enter number of samples", Accept::NUMBER).default(self.opts.samples.to_string()),
            Ask::Match => Prompt::new("Enter match method", curves::KW).kw(&["Parameter", "Length"]).default(self.opts.how.name()),
            Ask::Curve if self.first.is_none() => Prompt::new("Select first curve to tween", Accept::POINT).kw(OPTIONS),
            Ask::Curve => Prompt::new("Select second curve to tween", Accept::POINT).kw(OPTIONS),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        if self.ask != Ask::Curve {
            return self.option(&i);
        }
        match i {
            Input::Keyword(k) => {
                self.ask = match k.as_str() {
                    "Number" => Ask::Number,
                    "Match" => Ask::Match,
                    "Samples" => Ask::Samples,
                    _ => Ask::Curve,
                };
                Ok(Step::Continue)
            }
            Input::Point(p) => self.pick(s, p),
            Input::Enter | Input::Cancel => Ok(Step::Cancel),
            _ => Ok(Step::Continue),
        }
    }
    fn preview(&self, s: &Session, c: Vec2) -> Vec<EntityKind> {
        let (Some(h1), Ask::Curve) = (self.first, self.ask) else { return Vec::new() };
        let Some(h2) = curves::pick_at(s, c).filter(|h| *h != h1) else { return Vec::new() };
        let (Ok(a), Ok(b)) = (curves::entity(s, h1), curves::entity(s, h2)) else { return Vec::new() };
        let small = |k: &EntityKind| match k {
            EntityKind::Spline(sp) => sp.control.len() <= MAX_PREVIEW_CONTROL,
            EntityKind::LwPolyline(p) => p.vertices.len() <= MAX_PREVIEW_CONTROL,
            _ => true,
        };
        if !(small(&a.kind) && small(&b.kind)) {
            return Vec::new();
        }
        tweens(&a.kind, &b.kind, self.opts).unwrap_or_default()
    }
}
