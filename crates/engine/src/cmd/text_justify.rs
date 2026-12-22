//! JUSTIFYTEXT and SCALETEXT: change the justification of TEXT, MTEXT and block attributes
//! without moving what is drawn, and scale their height about a chosen base point.
//!
//! Both work on the text as it is drawn: the point a justification places the text by (its
//! alignment point, or an MTEXT's attachment point) is worked out from the text's own extents with
//! the same font code the renderer places it with, so what the drawing shows does not move.
//!
//! Adapted from storytold/cadcraft#3329 (storytold/cadcraft@723a3061, with the fixes
//! storytold/cadcraft@e18e74a8 for MTEXT in columns, storytold/cadcraft@9f822f59 for mirrored TEXT
//! and storytold/cadcraft@ab0121f3 for block references; MIT OR Apache-2.0, "ArtCraft Team and the
//! CADCraft contributors"), changed for DraftCraft: the commands sit in Modify > Object > Text
//! and on the Annotate tab's Text panel, objects on locked layers or outside an in-place
//! reference edit are left alone as our other modify commands leave them (`curves::is_locked`),
//! a text is measured by as many characters as the renderer draws (`MAX_SHAPED_CHARS`), and
//! SCALETEXT refuses a factor that would make a height or a point that is not finite.
//! [`drawn_width`] gives `properties.set` the width of a TEXT as drawn, for the second point of
//! Align and Fit.

use draftcraft_doc::{Drawing, EntityKind, HAlign, Handle, MText, Text, VAlign};
use draftcraft_fonts::{TextFont, TextParams, baseline_start, place};
use draftcraft_geom::{Mat3, Vec2, Vec3};
use serde_json::{Value, json};

use super::curves::KW;
use super::draw::justify;
use super::machines::{SelOutcome, SelectPhase, number};
use super::{CommandSpec, bad, f64_or, str_param, targets};
use crate::{Accept, Input, Interactive, Prompt, Result, Session, Step};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("justifytext", "Justify Text", run_justifytext)
            .menu(&["Modify", "Object", "Text", "Justify"])
            .params(
                "{handles? (default the selection; TEXT, MTEXT, attribute definitions and the attributes of block references), \
                 justify: \"Existing\" | Left | Align | Fit | Center | Middle | Right | TL | TC | TR | ML | MC | MR | BL | BC | BR} \
                 → {changed, locked, ignored}. The text stays where it is drawn; MTEXT takes the attachment points (Left, Align and Fit are bottom left, Center and Right \
                 attach at the baseline, as the bottom)",
            )
            .interactive(|_| Ok(Box::new(JustifyM::default()))),
        CommandSpec::new("scaletext", "Scale Text", run_scaletext)
            .menu(&["Modify", "Object", "Text", "Scale"])
            .params(
                "{handles? (as JUSTIFYTEXT), base?: \"Existing\" (default) | Left | Center | Middle | Right | TL | TC | TR | ML | MC | MR | BL | BC | BR, \
                 one of: height (the new height), factor (a scale factor), match (the handle of the text whose height to take)} \
                 → {changed, locked, ignored}. Each text is scaled about its own base point",
            )
            .interactive(|_| Ok(Box::new(ScaleM::default()))),
    ]
}

/// A justification as asked for: the text's own, or one the TEXT command names.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Just {
    Existing,
    Is(HAlign, VAlign),
}

fn parse_just(name: &str) -> Option<Just> {
    let n = name.trim();
    if n.eq_ignore_ascii_case("existing") || n.eq_ignore_ascii_case("e") {
        return Some(Just::Existing);
    }
    justify(n).map(|(h, v)| Just::Is(h, v))
}

/// The MTEXT attachment (1..=9) a TEXT justification stands for, a baseline as the bottom. Align
/// and Fit are bottom left, as AutoCAD's JUSTIFYTEXT has them for MTEXT.
fn attach_of(h: HAlign, v: VAlign) -> u8 {
    let col = match h {
        HAlign::Left | HAlign::Aligned | HAlign::Fit => 0,
        HAlign::Center | HAlign::Middle => 1,
        HAlign::Right => 2,
    };
    let row = match (h, v) {
        (HAlign::Middle, _) | (_, VAlign::Middle) => 1,
        (_, VAlign::Top) => 0,
        _ => 2,
    };
    row * 3 + col + 1
}

fn two_points(h: HAlign) -> bool {
    matches!(h, HAlign::Aligned | HAlign::Fit)
}

/// The part of a text's value the renderer shapes and draws (`MAX_SHAPED_CHARS` characters).
fn drawn_part(value: &str) -> &str {
    match value.char_indices().nth(draftcraft_render::MAX_SHAPED_CHARS) {
        Some((end, _)) => value.get(..end).unwrap_or(value),
        None => value,
    }
}

// ---------------- TEXT ----------------

/// A TEXT in its own frame: where its baseline starts, its rotation, and the height and width
/// factor it is drawn with (aligned and fit text are drawn between their points).
struct Frame {
    start: Vec2,
    rot: f64,
    height: f64,
    wf: f64,
    width: f64,
    font: TextFont,
    backwards: bool,
    upside_down: bool,
}

fn frame(d: &Drawing, t: &Text) -> Frame {
    let ts = d.text_style(&t.style).cloned().unwrap_or_default();
    let font = draftcraft_render::style_font(&ts);
    let value = drawn_part(&t.value);
    let (h, v) = draftcraft_render::text_align(t.halign, t.valign);
    // A TEXT is mirrored by its own flags, not its style's: it is drawn by them.
    let p = TextParams {
        insert: t.insert.xy(),
        align_pt: t.align_pt.map(|a| a.xy()),
        height: t.height,
        rotation: t.rotation,
        width_factor: t.width_factor,
        oblique: t.oblique,
        h,
        v,
        backwards: t.backwards,
        upside_down: t.upside_down,
    };
    let start = baseline_start(&font, value, &p);
    let mut f = Frame {
        start,
        rot: t.rotation,
        height: t.height,
        wf: t.width_factor,
        width: place(&font, value, &p).0.width,
        font,
        backwards: t.backwards,
        upside_down: t.upside_down,
    };
    if let (true, Some(end)) = (two_points(t.halign), t.align_pt) {
        // As the renderer fits it between its points.
        let len = t.insert.xy().dist(end.xy());
        let plain = TextParams { h: draftcraft_fonts::Align::Left, v: draftcraft_fonts::VAlign::Baseline, align_pt: None, ..p };
        let w = place(&f.font, value, &plain).0.width;
        if w > 1e-12 && len > 1e-12 {
            let k = len / w;
            if t.halign == HAlign::Aligned {
                f.height *= k;
            } else {
                f.wf *= k;
            }
        }
        f.rot = t.insert.xy().angle_to(end.xy());
        f.width = len;
    }
    f
}

/// The width of a TEXT along its baseline as it is drawn (aligned and fit text: the distance
/// between their points). `properties.set` puts the second point of Align and Fit that far from
/// the first.
pub(crate) fn drawn_width(d: &Drawing, t: &Text) -> f64 {
    frame(d, t).width
}

/// Where the text would be placed by justification `to` (not aligned or fit) for it to draw
/// where it is.
fn text_anchor(t: &Text, f: &Frame, to: (HAlign, VAlign)) -> Vec2 {
    let (h, v) = draftcraft_render::text_align(to.0, to.1);
    let p = TextParams {
        insert: Vec2::ZERO,
        align_pt: Some(Vec2::ZERO),
        height: f.height,
        rotation: f.rot,
        width_factor: f.wf,
        oblique: t.oblique,
        h,
        v,
        backwards: f.backwards,
        upside_down: f.upside_down,
    };
    f.start - baseline_start(&f.font, drawn_part(&t.value), &p)
}

/// The point a base-point option stands for on `t`: its alignment point for Existing.
fn text_base(t: &Text, f: &Frame, j: Just) -> Vec2 {
    match j {
        Just::Is(h, v) if !two_points(h) => text_anchor(t, f, (h, v)),
        _ => t.justify_point(),
    }
}

/// Give `t` justification `to` and keep it drawn where it is. Whether it changed.
fn justify_text(d: &Drawing, t: &mut Text, to: Just) -> bool {
    let Just::Is(h, v) = to else { return false };
    let f = frame(d, t);
    let z = t.insert.z;
    let (v, anchor) = if two_points(h) { (VAlign::Baseline, f.start) } else { (v, text_anchor(t, &f, (h, v))) };
    let end = Vec2::polar(f.start, f.width, f.rot);
    if !(anchor.is_finite() && end.is_finite() && f.height.is_finite() && f.wf.is_finite()) {
        return false;
    }
    t.height = f.height;
    t.width_factor = f.wf;
    t.rotation = f.rot;
    t.halign = h;
    t.valign = v;
    t.insert = anchor.to3(z);
    t.align_pt = if two_points(h) {
        Some(end.to3(z))
    } else if (h, v) == (HAlign::Left, VAlign::Baseline) {
        None
    } else {
        Some(anchor.to3(z))
    };
    true
}

// ---------------- MTEXT ----------------

/// The width and height of an MTEXT's block of text, as it is laid out.
fn mtext_block(d: &Drawing, m: &MText) -> (f64, f64) {
    let at = |attach: u8| {
        let probe = MText { insert: Vec3::new(0.0, 0.0, 0.0), rotation: 0.0, attach, ..m.clone() };
        draftcraft_render::layout_mtext_entity(d, &probe).bounds
    };
    let (tl, tr, bl) = (at(1), at(3), at(7));
    if tl.is_empty() || tr.is_empty() || bl.is_empty() {
        return (m.width.max(0.0), m.height);
    }
    // With columns the width is one column's; the block spans them all and their gutters.
    let w = if m.width > 0.0 && m.columns.is_none() { m.width } else { tl.min.x - tr.min.x };
    (w.max(0.0), (bl.min.y - tl.min.y).max(0.0))
}

/// The insertion point that attaches the MTEXT at `attach` with its text where it is.
fn mtext_anchor(d: &Drawing, m: &MText, attach: u8) -> Vec2 {
    let parts = |a: u8| (f64::from((a.clamp(1, 9) - 1) % 3), f64::from((a.clamp(1, 9) - 1) / 3));
    let (w, h) = mtext_block(d, m);
    let ((ca, ra), (cb, rb)) = (parts(m.attach), parts(attach));
    m.insert.xy() + Vec2::new((cb - ca) * w / 2.0, (ra - rb) * h / 2.0).rotate(m.rotation)
}

fn justify_mtext(d: &Drawing, m: &mut MText, to: Just) -> bool {
    let Just::Is(h, v) = to else { return false };
    let attach = attach_of(h, v);
    let at = mtext_anchor(d, m, attach);
    if !at.is_finite() {
        return false;
    }
    m.attach = attach;
    m.insert.x = at.x;
    m.insert.y = at.y;
    true
}

// ---------------- the objects ----------------

/// What a command did to the objects it was given.
#[derive(Default)]
struct Tally {
    changed: usize,
    locked: usize,
    ignored: usize,
}

impl Tally {
    fn json(&self) -> Value {
        json!({ "changed": self.changed, "locked": self.locked, "ignored": self.ignored })
    }
    fn note(&self) -> Option<String> {
        let mut parts = Vec::new();
        if self.locked > 0 {
            parts.push(format!("{} on a locked layer", self.locked));
        }
        if self.ignored > 0 {
            parts.push(format!("{} not changed", self.ignored));
        }
        (!parts.is_empty()).then(|| format!("{}.", parts.join(", ")))
    }
}

/// Run `text` on each TEXT, attribute definition and block attribute among `hs`, and `mtext` on
/// each MTEXT. Each returns whether it changed the object; the others are counted as ignored, and
/// objects on a locked layer are left alone. One document change per object.
fn edit_texts(
    s: &mut Session,
    hs: &[Handle],
    text: impl Fn(&Drawing, &mut Text) -> bool,
    mtext: impl Fn(&Drawing, &mut MText) -> bool,
) -> Result<Tally> {
    let mut tally = Tally::default();
    let mut seen = std::collections::HashSet::new();
    for h in hs {
        if !seen.insert(*h) {
            continue;
        }
        if super::curves::is_locked(s, *h) {
            tally.locked += 1;
            continue;
        }
        let d = s.doc()?;
        let Some(e) = d.entity(*h) else { continue };
        let mut kind = e.kind.clone();
        let (mut yes, mut no) = (0, 0);
        let mut count = |ok: bool| if ok { yes += 1 } else { no += 1 };
        match &mut kind {
            EntityKind::Text(t) => count(text(d, t)),
            EntityKind::MText(m) => count(mtext(d, m)),
            EntityKind::AttDef(a) if a.multiline.is_none() => count(text(d, &mut a.text)),
            // A multiline attribute, or a reference with no attributes, is counted as not changed.
            EntityKind::Insert(i) if i.attribs.is_empty() => count(false),
            EntityKind::Insert(i) => {
                for a in &mut i.attribs {
                    count(a.multiline.is_none() && text(d, &mut a.text));
                }
            }
            _ => no += 1,
        }
        if yes > 0 {
            s.doc_mut()?.modify_entity(*h, |e| e.kind = kind)?;
        }
        tally.changed += yes;
        tally.ignored += no;
    }
    Ok(tally)
}

fn done(s: &mut Session, name: &str, hs: &[Handle], t: &Tally) {
    if hs.is_empty() || t.changed == 0 {
        s.echo(format!("{name}: no text objects changed."));
    }
    if let Some(n) = t.note() {
        s.echo(n);
    }
    s.set_selection(Vec::new());
}

// ---------------- JUSTIFYTEXT ----------------

fn run_justifytext(s: &mut Session, p: &Value) -> Result<Value> {
    let name = str_param(p, "justify").ok_or_else(|| bad("justifytext", "`justify` is required (Existing, Left, Center, TL, ...)"))?;
    let to = parse_just(name).ok_or_else(|| bad("justifytext", format!("unknown justification \"{name}\"")))?;
    let hs = targets(s, p)?;
    let t = edit_texts(s, &hs, |d, t| justify_text(d, t, to), |d, m| justify_mtext(d, m, to))?;
    s.set_selection(Vec::new());
    Ok(t.json())
}

const JUSTIFY_KEYWORDS: [&str; 16] =
    ["Left", "Align", "Fit", "Center", "Middle", "Right", "TL", "TC", "TR", "ML", "MC", "MR", "BL", "BC", "BR", "Existing"];

#[derive(Default)]
struct JustifyM {
    sel: SelectPhase,
    picked: Option<Vec<Handle>>,
}

impl Interactive for JustifyM {
    fn name(&self) -> &'static str {
        "JUSTIFYTEXT"
    }
    fn begin(&mut self, s: &mut Session) -> Result<Step> {
        self.sel = SelectPhase::begin(s);
        if self.sel.done {
            self.picked = Some(self.sel.picked.clone());
        }
        Ok(Step::Continue)
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        if self.picked.is_some() {
            Prompt::new("Enter a justification option", KW).kw(&JUSTIFY_KEYWORDS).default("Existing")
        } else {
            self.sel.prompt()
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        let Some(hs) = self.picked.clone() else {
            return match self.sel.feed(s, &i)? {
                SelOutcome::More => Ok(Step::Continue),
                SelOutcome::Empty => Ok(Step::Done),
                SelOutcome::Done(hs) => {
                    self.picked = Some(hs);
                    Ok(Step::Continue)
                }
            };
        };
        let to = match &i {
            Input::Keyword(k) | Input::Text(k) => match parse_just(k) {
                Some(j) => j,
                None => {
                    s.echo("Invalid option keyword.");
                    return Ok(Step::Continue);
                }
            },
            Input::Enter => Just::Existing,
            Input::Cancel => return Ok(Step::Cancel),
            _ => return Ok(Step::Continue),
        };
        let t = edit_texts(s, &hs, |d, t| justify_text(d, t, to), |d, m| justify_mtext(d, m, to))?;
        done(s, "JUSTIFYTEXT", &hs, &t);
        Ok(Step::Done)
    }
}

// ---------------- SCALETEXT ----------------

/// How SCALETEXT is told the new size.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Size {
    Height(f64),
    Factor(f64),
}

/// The factor that scales `height` to `size`, when it is a usable one: positive, and leaving the
/// height finite.
fn factor(height: f64, size: Size) -> Option<f64> {
    let k = match size {
        Size::Height(h) => h / height,
        Size::Factor(k) => k,
    };
    (k.is_finite() && k > 0.0 && height > 0.0 && (height * k).is_finite()).then_some(k)
}

fn scale_text(d: &Drawing, t: &mut Text, base: Just, size: Size) -> bool {
    let f = frame(d, t);
    let at = text_base(t, &f, base);
    let Some(k) = factor(t.height, size).filter(|_| at.is_finite()) else { return false };
    let mut k3 = EntityKind::Text(t.clone());
    k3.transform(&Mat3::scale_about(at, k));
    match k3 {
        EntityKind::Text(new) if new.insert.is_finite() && new.align_pt.is_none_or(|a| a.is_finite()) => {
            *t = new;
            true
        }
        _ => false,
    }
}

fn scale_mtext(d: &Drawing, m: &mut MText, base: Just, size: Size) -> bool {
    let at = match base {
        Just::Is(h, v) => mtext_anchor(d, m, attach_of(h, v)),
        Just::Existing => m.insert.xy(),
    };
    let Some(k) = factor(m.height, size).filter(|_| at.is_finite()) else { return false };
    let mut kind = EntityKind::MText(m.clone());
    kind.transform(&Mat3::scale_about(at, k));
    match kind {
        EntityKind::MText(new) if new.insert.is_finite() && new.width.is_finite() => {
            *m = new;
            true
        }
        _ => false,
    }
}

fn scale_texts(s: &mut Session, hs: &[Handle], base: Just, size: Size) -> Result<Tally> {
    edit_texts(s, hs, |d, t| scale_text(d, t, base, size), |d, m| scale_mtext(d, m, base, size))
}

/// The height of the text `h` is, for Match object: a TEXT, MTEXT, attribute definition, or the
/// first attribute of a block reference.
fn height_of(s: &Session, h: Handle) -> Option<f64> {
    let e = s.doc().ok()?.entity(h)?;
    let v = match &e.kind {
        EntityKind::Text(t) => t.height,
        EntityKind::MText(m) => m.height,
        EntityKind::AttDef(a) => a.text.height,
        EntityKind::Insert(i) => i.attribs.first()?.text.height,
        _ => return None,
    };
    (v.is_finite() && v > 0.0).then_some(v)
}

/// SCALETEXT's `base`: Existing when not given; Align and Fit are no base points.
fn base_param(p: &Value) -> Result<Just> {
    let Some(n) = str_param(p, "base") else { return Ok(Just::Existing) };
    match parse_just(n) {
        Some(Just::Is(h, _)) if two_points(h) => Err(bad("scaletext", format!("`base` \"{n}\" is not a base point option"))),
        Some(j) => Ok(j),
        None => Err(bad("scaletext", format!("unknown base point \"{n}\""))),
    }
}

/// SCALETEXT's size: exactly one of `height`, `factor` and `match`.
fn size_param(s: &Session, p: &Value) -> Result<Size> {
    let given = |k: &str| p.get(k).filter(|v| !v.is_null());
    let num = |k: &str| given(k).map(|_| f64_or(p, k, f64::NAN));
    if ["height", "factor", "match"].iter().filter(|k| given(k).is_some()).count() != 1 {
        return Err(bad("scaletext", "give exactly one of `height`, `factor` or `match`"));
    }
    let positive = |k: &str, v: f64| if v.is_finite() && v > 0.0 { Ok(v) } else { Err(bad("scaletext", format!("`{k}` must be a positive number"))) };
    if let Some(v) = num("height") {
        return Ok(Size::Height(positive("height", v)?));
    }
    if let Some(v) = num("factor") {
        return Ok(Size::Factor(positive("factor", v)?));
    }
    let handle = given("match").and_then(|v| v.as_str().and_then(Handle::parse_hex).or_else(|| v.as_u64().map(Handle)));
    let h = handle.ok_or_else(|| bad("scaletext", "`match` must be an object handle"))?;
    Ok(Size::Height(height_of(s, h).ok_or_else(|| bad("scaletext", "`match` must be a text object"))?))
}

fn run_scaletext(s: &mut Session, p: &Value) -> Result<Value> {
    let base = base_param(p)?;
    let size = size_param(s, p)?;
    let hs = targets(s, p)?;
    let t = scale_texts(s, &hs, base, size)?;
    s.set_selection(Vec::new());
    Ok(t.json())
}

#[derive(Clone, Copy, PartialEq)]
enum Ask {
    Select,
    Base,
    Size,
    Match,
    Factor,
}

struct ScaleM {
    sel: SelectPhase,
    ask: Ask,
    picked: Vec<Handle>,
    base: Just,
}

impl Default for ScaleM {
    fn default() -> Self {
        ScaleM { sel: SelectPhase::default(), ask: Ask::Select, picked: Vec::new(), base: Just::Existing }
    }
}

impl ScaleM {
    fn finish(&mut self, s: &mut Session, size: Size) -> Result<Step> {
        let t = scale_texts(s, &self.picked, self.base, size)?;
        done(s, "SCALETEXT", &self.picked, &t);
        Ok(Step::Done)
    }
    fn selected(&mut self, hs: Vec<Handle>) -> Step {
        self.picked = hs;
        self.ask = Ask::Base;
        Step::Continue
    }
    fn base(&mut self, s: &mut Session, i: &Input) -> Step {
        self.base = match i {
            Input::Enter => Just::Existing,
            Input::Keyword(k) | Input::Text(k) => match parse_just(k) {
                Some(Just::Is(h, _)) if two_points(h) => return Step::Continue,
                Some(j) => j,
                None => {
                    s.echo("Invalid option keyword.");
                    return Step::Continue;
                }
            },
            _ => return Step::Continue,
        };
        self.ask = Ask::Size;
        Step::Continue
    }
    fn size(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        match i {
            Input::Keyword(k) if k == "Match object" => {
                self.ask = Ask::Match;
                Ok(Step::Continue)
            }
            Input::Keyword(k) if k == "Scale factor" => {
                self.ask = Ask::Factor;
                Ok(Step::Continue)
            }
            Input::Text(t) => match number(&t).filter(|h| h.is_finite() && *h > 0.0) {
                Some(h) => self.finish(s, Size::Height(h)),
                None => {
                    s.echo("Requires a positive height.");
                    Ok(Step::Continue)
                }
            },
            Input::Enter => match self.picked.iter().find_map(|h| height_of(s, *h)) {
                Some(h) => self.finish(s, Size::Height(h)),
                None => Ok(Step::Done),
            },
            _ => Ok(Step::Continue),
        }
    }
    fn matched(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        match i {
            Input::Pick(hs) => match hs.iter().find_map(|h| height_of(s, *h)) {
                Some(h) => self.finish(s, Size::Height(h)),
                None => {
                    if !hs.is_empty() {
                        s.echo("Object selected is not text.");
                    }
                    Ok(Step::Continue)
                }
            },
            Input::Enter => Ok(Step::Cancel),
            _ => Ok(Step::Continue),
        }
    }
    fn factor(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        match i {
            Input::Text(t) => match number(&t).filter(|k| k.is_finite() && *k > 0.0) {
                Some(k) => self.finish(s, Size::Factor(k)),
                None => {
                    s.echo("Requires a positive scale factor.");
                    Ok(Step::Continue)
                }
            },
            Input::Enter => self.finish(s, Size::Factor(1.0)),
            _ => Ok(Step::Continue),
        }
    }
}

impl Interactive for ScaleM {
    fn name(&self) -> &'static str {
        "SCALETEXT"
    }
    fn begin(&mut self, s: &mut Session) -> Result<Step> {
        self.sel = SelectPhase::begin(s);
        if self.sel.done {
            let hs = self.sel.picked.clone();
            return Ok(self.selected(hs));
        }
        Ok(Step::Continue)
    }
    fn prompt(&self, s: &Session) -> Prompt {
        match self.ask {
            Ask::Select => self.sel.prompt(),
            Ask::Base => {
                let kw: Vec<&str> = JUSTIFY_KEYWORDS.into_iter().filter(|k| !matches!(*k, "Align" | "Fit")).collect();
                Prompt::new("Enter a base point option for scaling", KW).kw(&kw).default("Existing")
            }
            Ask::Size => {
                let cur = self.picked.iter().find_map(|h| height_of(s, *h));
                let p = Prompt::new("Specify new height", Accept::NUMBER).kw(&["Match object", "Scale factor"]);
                match cur {
                    Some(c) => p.default(format!("{c:.4}")),
                    None => p,
                }
            }
            Ask::Match => Prompt::new("Select a text object with the height to match", Accept::SELECT),
            Ask::Factor => Prompt::new("Specify scale factor", Accept::NUMBER).default("1"),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        if i == Input::Cancel {
            return Ok(Step::Cancel);
        }
        match self.ask {
            Ask::Select => match self.sel.feed(s, &i)? {
                SelOutcome::More => Ok(Step::Continue),
                SelOutcome::Empty => Ok(Step::Done),
                SelOutcome::Done(hs) => Ok(self.selected(hs)),
            },
            Ask::Base => Ok(self.base(s, &i)),
            Ask::Size => self.size(s, i),
            Ask::Match => self.matched(s, i),
            Ask::Factor => self.factor(s, i),
        }
    }
}
