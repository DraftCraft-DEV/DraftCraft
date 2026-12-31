//! Interactive commands: prompts, inputs and the command-line coordinate grammar.

use draftcraft_doc::{EntityKind, Handle};
use draftcraft_geom::{Mat3, Vec2};
use serde::Serialize;

use crate::{Result, Session};

/// What the current prompt accepts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Accept {
    pub point: bool,
    pub number: bool,
    pub text: bool,
    pub select: bool,
    /// Enter is meaningful (ends the command or takes the default).
    pub enter: bool,
}

impl Accept {
    pub const POINT: Accept = Accept { point: true, number: false, text: false, select: false, enter: true };
    pub const POINT_OR_NUMBER: Accept = Accept { point: true, number: true, text: false, select: false, enter: true };
    pub const NUMBER: Accept = Accept { point: false, number: true, text: false, select: false, enter: true };
    pub const TEXT: Accept = Accept { point: false, number: false, text: true, select: false, enter: true };
    pub const SELECT: Accept = Accept { point: true, number: false, text: false, select: true, enter: true };
}

/// Prompts that ask for one of their keywords, which AutoCAD 2024 writes without "or" before them:
/// "Enter an option [?/Make/Set/…]:", "Enter layout option [Copy/Delete/…/?] <set>:", "New color
/// [Truecolor/COlorbook] <BYLAYER>:". A prompt asking for something else besides its keywords has
/// it: "Enter block name or [?]:", "Specify insertion base point or [Basepoint/…]:". Read from
/// AutoCAD's command line over measured runs, where no prompt was written both ways; DraftCraft's
/// own prompts for an option follow the same rule ("Path type [Full/Relative/None] <Full>:" of
/// IMAGEATTACH and PDFATTACH).
const NO_OR: [&str; 30] = [
    "Bring to front",
    "Calculate rectangle dimensions based on",
    "Choose mode for selected object conversion",
    "Create annotative block",
    "Enter a configuration option",
    "Enter a dimension style option",
    "Enter a plotting preference",
    "Enter an annotation option",
    "Enter an option",
    "Enter an option to change",
    "Enter attribute visibility setting",
    "Enter justification",
    "Enter layout option",
    "Enter leader format option",
    "Enter line spacing type",
    "Enter object ordering option",
    "Enter option",
    "Enter polyline linetype generation option",
    "Enter property to change",
    "Enter the type of array",
    "Enter type of unused objects to purge",
    "Enter viewport arrangement",
    "Explode block",
    "New color",
    "Orient relative to sheet in paper space viewports",
    "Path type",
    "Select a content type",
    "Select a leader type",
    "Use landing",
    "Viewport View Locking",
];

/// The part of a solid a point prompt picks: the edge or the face nearest the click.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum SubObject {
    Edge,
    Face,
}

/// A prompt shown on the command line.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Prompt {
    pub message: String,
    /// Keyword options, written with their shortcut letters capitalised (e.g. "Undo", "Close").
    pub keywords: Vec<String>,
    pub default: Option<String>,
    pub accept: Accept,
    /// Rubber-band origin (for direct distance entry, ortho and polar).
    pub base: Option<Vec2>,
    /// The command resolves deferred tangent/perpendicular snaps ([`Input::Deferred`]) at this
    /// prompt (a point with no base yet, e.g. the first point of a line). Elsewhere a deferred
    /// pick arrives as the plain point it was picked at.
    pub deferred: bool,
    /// The base is a rectangle's first corner (ZOOM Window, PLOTWINDOW, RECTANG, ARRAYRECT's unit
    /// cell): ortho does not bend the opposite corner, so the rectangle keeps its area.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub corner: bool,
    /// The grip this prompt stretches (one hot grip at the STRETCH prompt), as (object, grip
    /// index): Dynamic Input shows its dimensions ([`crate::grip_dims`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grip: Option<(Handle, usize)>,
    /// A visual chooser the UI can show for this prompt; a choice made in it is entered as
    /// [`Input::Text`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub picker: Option<Picker>,
    /// Shown as written, without keywords, a default or a colon added: an AutoLISP `get…`
    /// prompt (the routine writes all of it).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub raw: bool,
    /// The prompt asks for a distance from `base` (a radius, a diameter, a length), and a point
    /// answers with its distance from it: Dynamic Input shows one distance field instead of the
    /// pointer boxes.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub distance: bool,
    /// The prompt asks for a height above the last point (a solid's height): in a 3D view the
    /// cursor's height there is the answer, entered as a number ([`Input::Text`]).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub vertical: bool,
    /// The point answers by picking the edge or face of a solid nearest to it: the 3D view
    /// lights that part up under the cursor and takes a click only on one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sub: Option<SubObject>,
    /// The prompt picks one object whatever it says: an AutoLISP `entsel`/`nentsel`, whose message
    /// the routine writes, so it cannot be read for the word "Select" (#1598).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub picks_one: bool,
}

/// Parse `@distance<angle` (relative polar), returning `(distance, angle in radians)`. The
/// world-relative forms `@*distance<angle` and `*@distance<angle` measure the angle in the WCS.
/// Returns `None` for any other form.
pub fn parse_polar_text(text: &str, angles: &crate::units::AngleSettings) -> Option<(f64, f64)> {
    let t = text.trim();
    let (mut world, t) = match t.strip_prefix('*') {
        Some(r) => (true, r.trim_start()),
        None => (false, t),
    };
    let body = t.strip_prefix('@')?.trim(); // relative form only
    let body = match body.strip_prefix('*') {
        Some(r) => {
            world = true;
            r.trim_start()
        }
        None => body,
    };
    let angles = if world { angles.world() } else { *angles };
    let (d, a) = body.split_once('<')?;
    // Read as `parse_point_in` reads it, fractions (`1/2`) included.
    let dist = crate::units::parse_distance(d)?;
    // The direction `@d<a` draws along, as `parse_point_in` reads it (ANGBASE, ANGDIR and the
    // UCS applied): a world angle.
    let a = a.trim();
    let angle = if a.starts_with('<') { angles.direction(&format!("<{a}"))? } else { angles.direction(a)? };
    (dist.is_finite() && angle.is_finite()).then_some((dist, angle))
}

/// A visual chooser for a prompt ([`Prompt::picker`]).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Picker {
    /// A hatch pattern by name (see [`crate::pattern_choices`]); holds the current pattern.
    HatchPattern(String),
    /// A drawing file (DWG or DXF) chosen in the file dialog: `~` at -INSERT's block name
    /// prompt. The UI opens its dialog once and enters the chosen path, or Enter when it is
    /// closed without one; where there is no file dialog the path is typed at the prompt.
    DrawingFile,
}

impl Prompt {
    pub fn new(message: impl Into<String>, accept: Accept) -> Self {
        Prompt { message: message.into(), accept, ..Default::default() }
    }
    /// The grip being stretched (the `grip` field).
    pub fn grip(mut self, g: (Handle, usize)) -> Self {
        self.grip = Some(g);
        self
    }
    /// The visual chooser the UI can show (the `picker` field).
    pub fn picker(mut self, p: Picker) -> Self {
        self.picker = Some(p);
        self
    }
    pub fn kw(mut self, k: &[&str]) -> Self {
        self.keywords = k.iter().map(ToString::to_string).collect();
        self
    }
    pub fn base(mut self, p: Vec2) -> Self {
        self.base = Some(p);
        self
    }
    pub fn base_opt(mut self, p: Option<Vec2>) -> Self {
        self.base = p;
        self
    }
    /// The base is a window's first corner (the `corner` field).
    pub fn corner(mut self, p: Vec2) -> Self {
        self.base = Some(p);
        self.corner = true;
        self
    }
    /// Asks for a distance from the base (the `distance` field).
    pub fn distance(mut self) -> Self {
        self.distance = true;
        self
    }
    /// Picks an edge or a face of a solid (the `sub` field).
    pub fn picks_part(mut self, s: SubObject) -> Self {
        self.sub = Some(s);
        self
    }
    /// Asks for a height above the last point (the `vertical` field).
    pub fn vertical(mut self) -> Self {
        self.vertical = true;
        self
    }
    /// Accept deferred tangent/perpendicular snaps (the `deferred` field).
    pub fn deferred(mut self) -> Self {
        self.deferred = true;
        self
    }
    pub fn default(mut self, d: impl Into<String>) -> Self {
        self.default = Some(d.into());
        self
    }
    /// The prompt picks objects: a "Select objects" prompt, one that says it picks a single object
    /// ([`Prompt::picks_one`]), or a point prompt whose click selects one ("Select object to
    /// offset", "Select first line"…, the commands that pick a single object themselves). The UI
    /// shows the pick box there. The wording is only read where the engine wrote it: a routine
    /// writes its own message (`raw`), which may open with "Select" and still ask for a point,
    /// and says through `picks_one` when it picks instead (#1635 review).
    pub fn picks_objects(&self) -> bool {
        self.picks_one || self.accept.select || (self.accept.point && !self.raw && self.message.starts_with("Select"))
    }
    /// "Specify next point or [Undo/Close] <default>:".
    pub fn display(&self) -> String {
        if self.raw {
            return self.message.trim_matches(['\n', '\r']).to_string();
        }
        let mut s = self.message.clone();
        if !self.keywords.is_empty() {
            s.push_str(self.keyword_lead());
            s.push_str(&self.keywords.join("/"));
            s.push(']');
        }
        if let Some(d) = &self.default {
            s.push_str(&format!(" <{d}>"));
        }
        s.push(':');
        s
    }
    /// What goes between the message and its keywords. A question offers its answers ("Fix any
    /// errors detected? [Yes/No]"), and so does a prompt for an option ([`NO_OR`]): " [". Anything
    /// else offers options besides what it asks for ("Specify next point or [Undo]"): " or [". With
    /// no message, "[". The command line in the window draws the keywords itself and takes this
    /// too.
    pub fn keyword_lead(&self) -> &'static str {
        if self.message.is_empty() {
            "["
        } else if self.message.ends_with('?') || NO_OR.contains(&self.message.as_str()) {
            " ["
        } else {
            " or ["
        }
    }
    /// Match typed text against keywords: full word or the capitalised shortcut, case-insensitive.
    pub fn match_keyword(&self, text: &str) -> Option<String> {
        let t = text.trim();
        if t.is_empty() {
            return None;
        }
        let tl = t.to_ascii_lowercase();
        let keys = self.keywords.iter().map(|k| {
            let shortcut: String = k.chars().filter(|c| c.is_ascii_uppercase() || c.is_ascii_digit()).collect::<String>().to_ascii_lowercase();
            let shortcut =
                if shortcut.is_empty() { k.chars().next().map(|c| c.to_ascii_lowercase().to_string()).unwrap_or_default() } else { shortcut };
            (k, k.to_ascii_lowercase(), shortcut)
        });
        // A whole keyword or its capital-letter shortcut wins over a prefix of another keyword
        // (`M` is Multiple, not a prefix of mEthod). A prefix reaches past the keyword's last
        // capital, as in AutoCAD: `L` is none of LAyer, LType, ltScale or LWeight (AutoCAD 2024's
        // CHPROP: "Ambiguous response, please clarify..."), `LTS` is ltScale.
        let past_capitals = |k: &str| k.char_indices().rfind(|(_, c)| c.is_ascii_uppercase() || c.is_ascii_digit()).map_or(1, |(i, _)| i + 1);
        keys.clone()
            .find(|(_, kl, sc)| tl == *kl || tl == *sc)
            .or_else(|| keys.clone().find(|(k, kl, _)| tl.len() >= past_capitals(k) && kl.starts_with(&tl)))
            .map(|(k, _, _)| k.clone())
    }
}

/// An input to the active command.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum Input {
    Point(Vec2),
    /// A deferred tangent/perpendicular snap, only sent to prompts that accept it
    /// (`Prompt.deferred`).
    Deferred(crate::snap::Deferred),
    Keyword(String),
    /// Free text or a number/distance/angle to be parsed by the command.
    Text(String),
    /// Objects picked during a selection prompt.
    Pick(Vec<Handle>),
    Enter,
    Cancel,
}

/// What happens after an input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Continue,
    Done,
    Cancel,
}

/// A prompt-driven command.
pub trait Interactive: Send {
    fn name(&self) -> &'static str;
    fn prompt(&self, s: &Session) -> Prompt;
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step>;
    /// Called once when the command starts (may finish at once, e.g. with a pickfirst selection).
    fn begin(&mut self, _s: &mut Session) -> Result<Step> {
        Ok(Step::Continue)
    }
    /// Called when the command is cancelled from outside (Esc, or another command starting),
    /// before it finishes: what it records on every exit path.
    fn cancelled(&mut self, _s: &mut Session) {}
    /// Rubber-band geometry for the cursor position.
    fn preview(&self, _s: &Session, _cursor: Vec2) -> Vec<EntityKind> {
        Vec::new()
    }
    /// Preview objects drawn with their own properties (colour, layer, linetype) rather than
    /// the current layer's, as [`Interactive::preview`]'s are: a block reference re-evaluated
    /// under the cursor, drawn as it will look. Drawn under the rubber band.
    fn preview_objects(&self, _s: &Session, _cursor: Vec2) -> Vec<draftcraft_doc::Entity> {
        Vec::new()
    }
    /// What picking the object `h` at the cursor would do to it, when the command shows that
    /// before the click (TRIM, EXTEND). `None`: it doesn't, and the object is highlighted whole.
    fn pick_preview(&self, _s: &Session, _h: Handle, _cursor: Vec2) -> Option<PickPreview> {
        None
    }
    /// The preview as existing objects under one transform, when it is that (MOVE, COPY,
    /// ROTATE, SCALE). The UI then draws them from geometry uploaded once instead of rebuilding
    /// the transformed copies every frame; `None` falls back to [`Interactive::preview`].
    fn drag(&self, _s: &Session, _cursor: Vec2) -> Option<Drag> {
        None
    }
    /// The multiline text being typed (MTEXT, once its box is known) with empty contents: where
    /// the UI places its in-place editor and with which height, width and justification.
    fn editing_mtext(&self) -> Option<draftcraft_doc::MText> {
        None
    }
    /// The text the in-place editor edits: where, how, its current contents and what kind of
    /// object holds it. By default the new multiline text of [`Interactive::editing_mtext`].
    fn text_editor(&self) -> Option<TextEditor> {
        self.editing_mtext().map(|mtext| TextEditor { mtext, kind: EditorKind::NewMText, key: String::new(), extents: None })
    }
    /// The in-place editor's object properties for the multiline text it edits (justification,
    /// line spacing, columns, background mask, text style, height, annotative), applied with
    /// the text it answers next. `false` when this command edits no multiline text.
    fn set_text_props(&mut self, _props: &TextProps) -> bool {
        false
    }
    /// What the drawing area shows in place of the drawing while the command runs (DVIEW draws
    /// only its preview set); `None` shows the drawing.
    fn display_only(&self, _s: &Session) -> Option<DisplayOnly> {
        None
    }
    /// The attribute values the command waits for, all at once, when the UI should ask for them
    /// in the Edit Attributes dialog (INSERT with ATTDIA 1). Typed answers still work.
    fn attribute_entry(&self) -> Option<AttribEntry> {
        None
    }
}

/// See [`Interactive::attribute_entry`]: the block being inserted and the attributes asked for,
/// in order. (The shape of storytold/cadcraft#3411's, MIT OR Apache-2.0, so that later syncs
/// stay easy.)
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttribEntry {
    pub block: String,
    pub rows: Vec<AttribAsk>,
    /// The drawing the command runs in ([`crate::DocState::uid`]) and its number in
    /// [`Session::commands_started`], stamped by [`Session::attribute_entry`]: a dialog draft
    /// belongs to one command, so a command started afterwards never takes it.
    pub drawing: u64,
    pub command: u64,
}

/// One attribute an INSERT asks for: its tag, prompt and default value; the value of a Verify
/// one is asked again once every value is in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AttribAsk {
    pub tag: String,
    pub prompt: String,
    pub default: String,
    pub verify: bool,
}

/// The most answers [`AttribEntry::answers`] gives: every row and each Verify row again.
const MAX_ANSWERS: usize = 2 * MAX_ATTRIB_ROWS;

/// The most attributes the Edit Attributes dialog lists (a block's definitions are file input).
pub const MAX_ATTRIB_ROWS: usize = 4096;

impl AttribEntry {
    /// An entry as the command builds it, before [`Session::attribute_entry`] stamps the drawing
    /// and command number it belongs to.
    pub(crate) fn idle(block: String, rows: Vec<AttribAsk>) -> Self {
        AttribEntry { block, rows, drawing: 0, command: 0 }
    }

    /// The answers that give the attributes `values` (one per row, in order; a missing one is
    /// the default) when typed in turn: every value, then each Verify attribute's again, as
    /// INSERT asks them once the dialog has shown the values.
    pub fn answers(&self, values: &[String]) -> Vec<String> {
        let value = |i: usize| values.get(i).cloned().unwrap_or_else(|| self.rows.get(i).map(|r| r.default.clone()).unwrap_or_default());
        let mut out: Vec<String> = (0..self.rows.len()).map(value).collect();
        out.extend(self.rows.iter().enumerate().filter(|(_, r)| r.verify).map(|(i, _)| value(i)));
        out.truncate(MAX_ANSWERS);
        out
    }
}

/// What the in-place text editor edits ([`Interactive::text_editor`]). The editor answers the
/// command's text prompt with the new contents (`Input::Text`), or Enter to keep the old text.
/// (The shape of storytold/cadcraft#3345's, MIT OR Apache-2.0, so that later syncs stay easy.)
#[derive(Clone, Debug, PartialEq)]
pub struct TextEditor {
    /// Where the box sits (insertion point, attachment, rotation), its width (0: grows with the
    /// text), text height and style; `contents` is the text to start from.
    pub mtext: draftcraft_doc::MText,
    pub kind: EditorKind,
    /// Which object is being edited (its handle; empty for new text): another key means another
    /// text to load.
    pub key: String,
    /// The drawn text's extents in drawing units, when known (one line of text): the box covers
    /// them, whatever the justification.
    pub extents: Option<draftcraft_geom::Bounds2>,
}

/// What the in-place editor's Text Editor tab sets on the multiline text as an object, beside its
/// contents ([`Interactive::set_text_props`]): the MTEXT's attachment (DXF 71), height (40), text
/// style (7), line spacing factor and style (44, 73), columns (75…), background mask (90, 63/421,
/// 45) and whether it is annotative. Values from outside are hostile: [`TextProps::apply_to`]
/// keeps them in range.
#[derive(Clone, Debug, PartialEq)]
pub struct TextProps {
    pub attach: u8,
    pub height: f64,
    pub style: String,
    pub line_spacing: f64,
    pub line_spacing_exact: bool,
    pub columns: Option<draftcraft_doc::MTextColumns>,
    pub background: Option<draftcraft_doc::MTextBackground>,
    /// `Some`: make the text annotative or not; `None`: as its text style says (new text) or as
    /// it is (existing text).
    pub annotative: Option<bool>,
}

impl TextProps {
    /// The properties `m` has now (annotative left as it is).
    pub fn of(m: &draftcraft_doc::MText) -> TextProps {
        TextProps {
            attach: m.attach,
            height: m.height,
            style: m.style.clone(),
            line_spacing: m.line_spacing,
            line_spacing_exact: m.line_spacing_exact,
            columns: m.columns.clone(),
            background: m.background.clone(),
            annotative: None,
        }
    }

    /// Set these properties on `m`, each kept in its valid range: attachment 1..=9, a positive
    /// height, line spacing 0.25..=4 (as AutoCAD takes it), 1..=100 columns of positive height
    /// and a mask offset of 1..=5.
    pub fn apply_to(&self, m: &mut draftcraft_doc::MText) {
        m.attach = self.attach.clamp(1, 9);
        if self.height.is_finite() && self.height > 0.0 && self.height < 1e6 {
            m.height = self.height;
        }
        let style: String = self.style.chars().filter(|c| !c.is_control()).take(255).collect();
        if !style.trim().is_empty() {
            m.style = style;
        }
        if self.line_spacing.is_finite() {
            m.line_spacing = self.line_spacing.clamp(0.25, 4.0);
        }
        m.line_spacing_exact = self.line_spacing_exact;
        m.columns = self.columns.clone().and_then(|mut c| {
            let ok = |v: f64| v.is_finite() && v > 0.0 && v < 1e6;
            c.count = c.count.clamp(1, 100);
            c.gutter = if c.gutter.is_finite() { c.gutter.clamp(0.0, 1e6) } else { 0.0 };
            c.heights.retain(|h| ok(*h));
            c.heights.truncate(100);
            if !ok(c.height) {
                c.height = c.heights.iter().copied().reduce(f64::max)?;
            }
            Some(c)
        });
        m.background = self.background.clone().map(|mut b| {
            b.mask &= 0x13;
            b.scale = if b.scale.is_finite() { b.scale.clamp(1.0, 5.0) } else { 1.5 };
            b
        });
    }
}

/// The kind of text the in-place editor edits.
#[derive(Clone, Debug, PartialEq)]
pub enum EditorKind {
    /// Multiline text being created (MTEXT).
    NewMText,
    /// Existing multiline text: an MTEXT, a multileader's text.
    MText,
    /// One line of plain text (TEXT, attribute definition): no formatting, Enter finishes.
    Line,
    /// A dimension's text, one line: `<>` stands for the measured value, shown as `measured`.
    Dimension { measured: String },
}

/// See [`Interactive::display_only`]: the only things drawn in the current view while a command
/// runs. The whole drawing is drawn again when it ends.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DisplayOnly {
    /// Objects of the drawing, drawn as they are.
    pub handles: Vec<Handle>,
    /// Geometry that is not in the drawing (DVIEW's sample house, or an insert of the drawing's
    /// DVIEWBLOCK block), with its own properties.
    pub extra: Vec<draftcraft_doc::Entity>,
}

/// See [`Interactive::pick_preview`]. With neither part, the click would change nothing.
#[derive(Clone, Debug, Default)]
pub struct PickPreview {
    /// The part of the object the click would take away.
    pub removed: Option<EntityKind>,
    /// What the click would turn the object into, when it would grow.
    pub becomes: Option<EntityKind>,
}

/// See [`Interactive::drag`].
#[derive(Clone, Debug)]
pub struct Drag {
    pub handles: Vec<Handle>,
    pub matrix: Mat3,
    /// Rubber-band geometry drawn as well (the base-to-cursor line), and dragged objects the
    /// matrix can't draw (text MIRROR keeps readable), already transformed.
    pub extra: Vec<EntityKind>,
    /// The dragged objects are the clipboard's ([`Session::clipboard`]), not `handles`.
    pub clipboard: bool,
}

/// Parse a typed point: `x,y[,z]`, `@dx,dy`, `@dist<angle`, `dist<angle`, `#x,y` (absolute),
/// `*x,y` and `*@dx,dy`/`@*dx,dy` (world coordinates: the same as the plain forms, as there is no
/// UCS yet).
/// Relative forms use `last`. Polar angles read the default angle settings (degrees from +X,
/// counterclockwise); `parse_point_with` reads a drawing's.
pub fn parse_point(text: &str, last: Vec2) -> Option<Vec2> {
    parse_point_with(text, last, &crate::units::AngleSettings::default())
}

/// `parse_point` with polar angles read per `angles` (AUNITS, ANGBASE, ANGDIR); `d<<a` and
/// `d<<<a` measure from +X counterclockwise (in degrees and in AUNITS).
pub fn parse_point_with(text: &str, last: Vec2, angles: &crate::units::AngleSettings) -> Option<Vec2> {
    parse_point_in(text, last, angles, &crate::ucs::UcsFrame::WORLD)
}

/// `parse_point_with` in a UCS: coordinates are UCS coordinates (`x,y` from its origin along its
/// axes, `@dx,dy` along its axes), and polar angles are measured as `angles` says (which carries
/// the UCS rotation, [`crate::units::AngleSettings::ucs`]). A `*` prefix reads the point in
/// world coordinates instead. `last` and the result are world points.
pub fn parse_point_in(text: &str, last: Vec2, angles: &crate::units::AngleSettings, ucs: &crate::ucs::UcsFrame) -> Option<Vec2> {
    let t = text.trim();
    if t.is_empty() {
        return None;
    }
    let (mut world, t) = match t.strip_prefix('*') {
        Some(r) => (true, r.trim_start()),
        None => (false, t),
    };
    let (rel, body) = if let Some(b) = t.strip_prefix('@') {
        let b = b.trim();
        match b.strip_prefix('*') {
            Some(r) => {
                world = true;
                (true, r.trim_start())
            }
            None => (true, b),
        }
    } else if let Some(b) = t.strip_prefix('#') {
        (false, b.trim())
    } else {
        (false, t)
    };
    if rel && body.is_empty() {
        return Some(last);
    }
    let (frame, angles) = if world { (crate::ucs::UcsFrame::WORLD, angles.world()) } else { (*ucs, *angles) };
    // `p`: a world displacement (polar, whose angle already says the UCS's direction), or UCS
    // coordinates (`x,y`).
    let p = if let Some((d, a)) = body.split_once('<') {
        let dist = crate::units::parse_distance(d)?;
        // `d<<a` / `d<<<a`: the override prefixes keep their `<<` / `<<<`.
        let ang = if a.starts_with('<') { angles.direction(&format!("<{a}"))? } else { angles.direction(a)? };
        let v = Vec2::from_angle(ang) * dist;
        if rel { last + v } else { frame.origin.xy() + v }
    } else {
        let parts: Vec<&str> = body.split(',').collect();
        if parts.len() < 2 || parts.len() > 3 {
            return None;
        }
        let x = crate::units::parse_distance(parts.first()?)?;
        let y = crate::units::parse_distance(parts.get(1)?)?;
        if let Some(z) = parts.get(2) {
            crate::units::parse_distance(z)?;
        }
        let v = Vec2::new(x, y);
        if rel { last + frame.vec_to_wcs(v) } else { frame.to_wcs(v) }
    };
    p.is_finite().then_some(p)
}

/// The Z of a point typed with three coordinates: `x,y,z` gives `z`, `@dx,dy,dz` gives
/// `last_z + dz`; `None` for any other point.
pub fn typed_z(text: &str, last_z: f64) -> Option<f64> {
    let t = text.trim();
    let t = t.strip_prefix('*').map_or(t, str::trim_start);
    let (rel, body) = match t.strip_prefix('@') {
        Some(b) => (true, b.trim()),
        None => (false, t.strip_prefix('#').unwrap_or(t).trim()),
    };
    let body = body.strip_prefix('*').map_or(body, str::trim_start);
    if body.contains('<') {
        return None;
    }
    let parts: Vec<&str> = body.split(',').collect();
    let z = crate::units::parse_distance(parts.get(2).filter(|_| parts.len() == 3)?)?;
    let z = if rel { last_z + z } else { z };
    z.is_finite().then_some(z)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_heights() {
        assert_eq!(typed_z("1,2,3", 9.0), Some(3.0));
        assert_eq!(typed_z("@1,2,3", 9.0), Some(12.0));
        assert_eq!(typed_z("#1,2,-4", 9.0), Some(-4.0));
        assert_eq!(typed_z("1,2", 9.0), None);
        assert_eq!(typed_z("5<30", 9.0), None);
        assert_eq!(typed_z("1,2,x", 9.0), None);
        assert_eq!(typed_z("1,2,1e400", 9.0), None);
    }

    #[test]
    fn points() {
        let last = Vec2::new(10.0, 10.0);
        assert_eq!(parse_point("3,4", last), Some(Vec2::new(3.0, 4.0)));
        assert_eq!(parse_point("3,4,5", last), Some(Vec2::new(3.0, 4.0)));
        assert_eq!(parse_point("@1,2", last), Some(Vec2::new(11.0, 12.0)));
        assert!(parse_point("@5<90", last).unwrap().near(Vec2::new(10.0, 15.0), 1e-9));
        assert!(parse_point("5<0", last).unwrap().near(Vec2::new(5.0, 0.0), 1e-9));
        assert_eq!(parse_point("#1,1", last), Some(Vec2::new(1.0, 1.0)));
        assert_eq!(parse_point("@", last), Some(last));
        assert_eq!(parse_point("*3,4", last), Some(Vec2::new(3.0, 4.0)));
        assert_eq!(parse_point("*@1,2", last), Some(Vec2::new(11.0, 12.0)));
        assert_eq!(parse_point("@*1,2", last), Some(Vec2::new(11.0, 12.0)));
        assert_eq!(parse_point("*", last), None);
        assert_eq!(parse_point("1", last), None);
        assert_eq!(parse_point("a,b", last), None);
        assert_eq!(parse_point("1,2,3,4", last), None);
    }

    #[test]
    fn keywords() {
        let p = Prompt::new("Specify next point", Accept::POINT).kw(&["Undo", "Close"]);
        assert_eq!(p.display(), "Specify next point or [Undo/Close]:");
        let q = Prompt::new("Erase polyline?", Accept::TEXT).kw(&["Yes", "No"]).default("No");
        assert_eq!(q.display(), "Erase polyline? [Yes/No] <No>:");
        // A prompt for an option has no "or", as AutoCAD writes it.
        let o = Prompt::new("Enter an option", Accept::TEXT).kw(&["Close", "Join"]);
        assert_eq!(o.display(), "Enter an option [Close/Join]:");
        let c = Prompt::new("New color", Accept::TEXT).kw(&["Truecolor", "COlorbook"]).default("BYLAYER");
        assert_eq!(c.display(), "New color [Truecolor/COlorbook] <BYLAYER>:");
        let b = Prompt::new("Enter block name", Accept::TEXT).kw(&["?"]);
        assert_eq!(b.display(), "Enter block name or [?]:");
        assert_eq!(p.match_keyword("u").as_deref(), Some("Undo"));
        assert_eq!(p.match_keyword("CL").as_deref(), Some("Close"));
        assert_eq!(p.match_keyword("x"), None);
        let q = Prompt::new("", Accept::POINT).kw(&["3P", "2P", "Ttr"]);
        assert_eq!(q.match_keyword("3p").as_deref(), Some("3P"));
        assert_eq!(q.match_keyword("t").as_deref(), Some("Ttr"));
        // A prefix reaches past the last capital (AutoCAD 2024's CHPROP: `L` is ambiguous).
        let c =
            Prompt::new("Enter property to change", Accept::TEXT).kw(&["Color", "LAyer", "LType", "ltScale", "LWeight", "Thickness", "TRansparency"]);
        assert_eq!(c.match_keyword("l"), None);
        assert_eq!(c.match_keyword("la").as_deref(), Some("LAyer"));
        assert_eq!(c.match_keyword("lts").as_deref(), Some("ltScale"));
        assert_eq!(c.match_keyword("s").as_deref(), Some("ltScale"));
        assert_eq!(c.match_keyword("tr").as_deref(), Some("TRansparency"));
        // Even when no other keyword starts with it: AutoCAD 2024 answers QDIM's `DA` with "Point or
        // option keyword required." and PEDIT's vertex `E` with "Invalid option keyword.".
        let q = Prompt::new("", Accept::POINT).kw(&[
            "Continuous",
            "Staggered",
            "Baseline",
            "Ordinate",
            "Radius",
            "Diameter",
            "datumPoint",
            "Edit",
            "seTtings",
        ]);
        assert_eq!(q.match_keyword("da"), None);
        assert_eq!(q.match_keyword("datump").as_deref(), Some("datumPoint"));
        assert_eq!(q.match_keyword("p").as_deref(), Some("datumPoint"));
        let v = Prompt::new("", Accept::TEXT).kw(&["Next", "Previous", "Break", "Insert", "Move", "Regen", "Straighten", "Tangent", "Width", "eXit"]);
        assert_eq!(v.match_keyword("e"), None);
        assert_eq!(v.match_keyword("ex").as_deref(), Some("eXit"));
    }
}
