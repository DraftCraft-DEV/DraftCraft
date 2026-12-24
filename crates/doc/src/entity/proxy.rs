//! Proxy graphics: the picture an object of another application saves of itself (DXF groups 92
//! or 160 and 310, the graphics block of a DWG entity's common data) for programs that don't
//! have that application. AutoCAD draws it with PROXYSHOW 1, and so does DraftCraft. The layout
//! follows the Open Design Alliance's public DWG specification ("Proxy Entity Graphics"): a
//! header (total size, chunk count), then chunks of (size, type, data), sizes in bytes including
//! the 8-byte chunk header, all little-endian.
//!
//! The picture becomes ordinary entities that only draw: drawn and measured like the contents of
//! a block, with layer 0, ByBlock colour, linetype and lineweight standing for the object's own
//! until a chunk sets them. Lines, polylines, circles and arcs keep their place in space; shells
//! and meshes become polyface meshes, so a 3D view shades them.
//!
//! Ported from storytold/cadcraft@6db635aa (`crates/doc/src/entity/proxy.rs`,
//! MIT OR Apache-2.0; see `NOTICE` and `ATTRIBUTION.md`, "Ported code") and changed for
//! DraftCraft: points stay in 3D (circles and arcs off the XY plane become 3D polylines rather
//! than being flattened), shells and meshes are read, with their edge and face visibility, and
//! text is drawn only in planes parallel to XY.
//!
//! Every count and size is hostile input: each is capped, and a chunk is never read past its
//! own size.

use super::{
    Arc, Circle, Common, Ellipse, Entity, EntityKind, Handle, Hatch, HatchLoop, Line, Lineweight, LwPolyline, PolyfaceMesh, Polyline3d, Text, Unknown,
};
use crate::RawTag;
use draftcraft_color::{Color, Rgb};
use draftcraft_geom::{PolyVertex, Vec2, Vec3};

/// Bytes of proxy graphics read at most from one object.
pub const MAX_PROXY_GRAPHICS: usize = 16 << 20;
/// Entities made at most from one object's proxy graphics.
const MAX_ENTITIES: usize = 100_000;
/// Vertices read at most from one chunk, and for one object's meshes together.
const MAX_VERTICES: usize = 1_000_000;
/// Face list entries read at most from one shell, and faces made at most for one object.
const MAX_FACES: usize = 2_000_000;
/// Matrices pushed at most.
const MAX_MATRICES: usize = 64;
/// Sides a full circle off the XY plane is drawn with.
const CIRCLE_SIDES: usize = 72;

/// The table names proxy graphics refer to by index, in the order of the file's tables.
#[derive(Clone, Debug, Default)]
pub struct ProxyTables {
    /// LAYER records in file order.
    pub layers: Vec<String>,
    /// LTYPE records in file order, without ByBlock and ByLayer (indices count only the others).
    pub linetypes: Vec<String>,
    /// Text styles (name, font file) in file order: a text chunk names its font, and the first
    /// style with that font draws it.
    pub styles: Vec<(String, String)>,
}

impl Unknown {
    /// Whether this is an object kept with its own data that DraftCraft doesn't model: an
    /// ACAD_PROXY_ENTITY (what another application's object is in a file).
    pub fn is_proxy(&self) -> bool {
        self.dxf_type.eq_ignore_ascii_case("ACAD_PROXY_ENTITY")
    }

    /// The proxy graphics bytes of an entity: the 310 groups after its size group (92, or 160 in
    /// newer files), cut to that size. An ACAD_PROXY_ENTITY holds them in its proxy data: the size
    /// group is the first after the `AcDbProxyEntity` subclass marker (from the start in a record
    /// without one), so a 92 or 160 among the entity's own groups before it isn't taken for it.
    /// An entity of another type kept as read holds them in its `AcDbEntity` part when it was
    /// saved with a picture of itself. Empty for an entity without graphics and for one whose
    /// data isn't hex.
    pub fn proxy_graphics_bytes(&self) -> Vec<u8> {
        let Some((at, size)) = self.graphics_size_group() else { return Vec::new() };
        // Reserve what the 310 groups hold, not what the size claims: a size far past the data
        // would otherwise reserve up to the cap for nothing.
        let held: usize = self.tags.iter().skip(at + 1).take_while(|t| t.code == 310).map(|t| t.value.trim().len() / 2).sum();
        let mut out = Vec::with_capacity(size.min(held));
        for t in self.tags.iter().skip(at + 1).take_while(|t| t.code == 310) {
            // Damaged data draws nothing rather than a picture cut at a guess.
            if !push_hex(&mut out, &t.value) {
                return Vec::new();
            }
            if out.len() >= size {
                break;
            }
        }
        out.truncate(size);
        out
    }

    /// Whether a DWG file of version `acadver` (`AC1032`) can hold this kept object as it was
    /// read: an ACAD_PROXY_ENTITY whose class's fields are DWG fields (group 70 is 0) in that
    /// version's drawing format (group 95's low word), of a class with a number (group 91).
    pub fn proxy_fits_dwg(&self, acadver: &str) -> bool {
        let Some(want) = proxy_format_number(acadver) else { return false };
        if !self.is_proxy() {
            return false;
        }
        let from = self.tags.iter().position(|t| t.code == 100 && t.value.trim() == "AcDbProxyEntity").map_or(0, |i| i + 1);
        let own = self.tags.get(from..).unwrap_or_default().iter().take_while(|t| t.code < 1000);
        let (mut class, mut format, mut original) = (None, None, None);
        for t in own {
            let v = t.value.trim().parse::<i64>().ok();
            match t.code {
                91 if class.is_none() => class = v,
                95 => format = v,
                70 => original = v,
                _ => {}
            }
        }
        let fits = class.is_some_and(|c| c >= 500) && original == Some(0) && format.is_some_and(|f| f >= 0 && (f & 0xFFFF) == i64::from(want));
        // From AutoCAD 2007 (format 27) the fields end with the flag of the object's text.
        fits && (want < 27 || {
            let (bytes, bits) = self.proxy_fields();
            proxy_string_tail_fits(&bytes, bits)
        })
    }

    /// The class's own fields of an ACAD_PROXY_ENTITY as the file stored them: the 310 groups
    /// after its group 93 (after the `AcDbProxyEntity` marker), and the number of bits it gives
    /// (at most what they hold). Empty when they aren't there or aren't hex.
    pub fn proxy_fields(&self) -> (Vec<u8>, usize) {
        let from = self.tags.iter().position(|t| t.code == 100 && t.value.trim() == "AcDbProxyEntity").map_or(0, |i| i + 1);
        let own = self.tags.get(from..).unwrap_or_default();
        let Some(at) = own.iter().take_while(|t| t.code < 1000).position(|t| t.code == 93) else { return (Vec::new(), 0) };
        let bits = own.get(at).and_then(|t| t.value.trim().parse::<usize>().ok()).unwrap_or(0);
        let mut out = Vec::new();
        for t in own.iter().skip(at + 1).take_while(|t| t.code == 310) {
            if out.len() >= MAX_PROXY_GRAPHICS || !push_hex(&mut out, &t.value) {
                return (Vec::new(), 0);
            }
        }
        let bits = bits.min(out.len().saturating_mul(8));
        (out, bits)
    }

    /// Where the proxy graphics size group (92, or 160 in newer files) is, and the size it gives
    /// (at most [`MAX_PROXY_GRAPHICS`]): in an ACAD_PROXY_ENTITY the first after the
    /// `AcDbProxyEntity` marker, in another kept entity the one in its `AcDbEntity` part.
    fn graphics_size_group(&self) -> Option<(usize, usize)> {
        let at = if self.is_proxy() {
            let from = self.tags.iter().position(|t| t.code == 100 && t.value.trim() == "AcDbProxyEntity").map_or(0, |m| m + 1);
            self.tags.iter().skip(from).take_while(|t| t.code < 1000).position(|t| t.code == 92 || t.code == 160).map(|i| from + i)
        } else {
            // The groups of the AcDbEntity subclass, up to the entity's own subclass marker.
            self.tags.iter().position(|t| t.code == 100 && t.value.trim() == "AcDbEntity").and_then(|m| {
                let own = self.tags.get(m + 1..)?;
                own.iter().take_while(|t| t.code != 100).position(|t| t.code == 92 || t.code == 160).map(|i| m + 1 + i)
            })
        }?;
        let size = self.tags.get(at).and_then(|t| t.value.trim().parse::<usize>().ok()).unwrap_or(0).min(MAX_PROXY_GRAPHICS);
        Some((at, size))
    }
}

/// Whether the first `bits` bits of `bytes`, the rest of an object's fields as a DWG file of
/// AutoCAD 2007 or later stores them, end as such fields end: with the flag that says whether the
/// object's text comes before it (the last bit) and, when it does, the size of that text (the 16
/// or 31 bits before the flag) within the fields. Fields that don't would be read as other text,
/// or not at all, once written: such an object is not written into a file of those versions.
pub fn proxy_string_tail_fits(bytes: &[u8], bits: usize) -> bool {
    let bits = bits.min(bytes.len().saturating_mul(8));
    let bit = |i: usize| bytes.get(i / 8).map(|b| u32::from((b >> (7 - i % 8)) & 1));
    // A 16-bit little-endian word (RS) starting at bit `at`, its bytes in stream order.
    let word = |at: usize| -> Option<u32> {
        let byte = |from: usize| (from..from.checked_add(8)?).try_fold(0u32, |v, i| Some((v << 1) | bit(i)?));
        Some(byte(at)? | (byte(at.checked_add(8)?)? << 8))
    };
    let Some(flag) = bits.checked_sub(1) else { return false };
    match bit(flag) {
        Some(0) => true,
        Some(_) => {
            let Some(mut at) = flag.checked_sub(16) else { return false };
            let Some(mut size) = word(at) else { return false };
            if size & 0x8000 != 0 {
                let Some(hi) = at.checked_sub(16).and_then(word) else { return false };
                at -= 16;
                size = (size & 0x7FFF) | (hi << 15);
            }
            usize::try_from(size).ok().is_some_and(|n| n <= at)
        }
        None => false,
    }
}

/// The number a proxy names the drawing format of a DWG version by (DXF group 95's low word):
/// AutoCAD's own numbering of its DWG formats. `None` for a version DraftCraft doesn't write.
pub fn proxy_format_number(acadver: &str) -> Option<u32> {
    Some(match acadver.trim().to_ascii_uppercase().as_str() {
        "AC1012" => 19,
        "AC1014" => 21,
        "AC1015" => 23,
        "AC1018" => 25,
        "AC1021" => 27,
        "AC1024" => 29,
        "AC1027" => 31,
        "AC1032" => 33,
        _ => return None,
    })
}

/// Entities made at most from the proxy graphics of one drawing's objects together.
const MAX_DRAWING_GRAPHICS: usize = 4_000_000;

/// The proxy capability flag that lets an object of the class be erased without its application
/// (DXF Reference, CLASSES section, group 90: 1 erase, 2 transform, 128 cloning allowed).
pub const PROXY_ERASE_ALLOWED: u32 = 0x1;
/// The proxy capability flags that let an object's colour, layer, linetype, linetype scale,
/// visibility, lineweight and plot style name be changed without its application (DXF Reference,
/// CLASSES section, group 90: 4, 8, 16, 32, 64, 256 and 512).
pub const PROXY_COLOR_CHANGE_ALLOWED: u32 = 0x4;
pub const PROXY_LAYER_CHANGE_ALLOWED: u32 = 0x8;
pub const PROXY_LINETYPE_CHANGE_ALLOWED: u32 = 0x10;
pub const PROXY_LTSCALE_CHANGE_ALLOWED: u32 = 0x20;
pub const PROXY_VISIBILITY_CHANGE_ALLOWED: u32 = 0x40;
pub const PROXY_LINEWEIGHT_CHANGE_ALLOWED: u32 = 0x100;
pub const PROXY_PLOTSTYLE_CHANGE_ALLOWED: u32 = 0x200;

impl crate::Drawing {
    /// The proxy capability flags (group 90 of its CLASS record) of the class of kept object `u`:
    /// for an ACAD_PROXY_ENTITY the class its group 91 numbers in the file's class order, for
    /// another kept entity the class of its type. `None` when the drawing doesn't have the class.
    pub fn proxy_flags(&self, u: &Unknown) -> Option<u32> {
        let name = if u.is_proxy() {
            let from = u.tags.iter().position(|t| t.code == 100 && t.value.trim() == "AcDbProxyEntity").map_or(0, |i| i + 1);
            let number = u.tags.iter().skip(from).take_while(|t| t.code < 1000).find(|t| t.code == 91)?.value.trim().parse::<usize>().ok()?;
            self.foreign.class_order.get(number.checked_sub(500)?)?.as_str()
        } else {
            u.dxf_type.as_str()
        };
        let class = self.foreign.classes.iter().find(|c| c.iter().any(|t| t.code == 1 && t.value.trim().eq_ignore_ascii_case(name.trim())))?;
        class.iter().find(|t| t.code == 90)?.value.trim().parse::<i64>().ok().and_then(|f| u32::try_from(f).ok())
    }

    /// The tables proxy graphics refer to by index: the drawing's layers, linetypes and text
    /// styles in the order read from the file.
    pub fn proxy_tables(&self) -> ProxyTables {
        let special = |n: &str| n.eq_ignore_ascii_case("ByBlock") || n.eq_ignore_ascii_case("ByLayer");
        ProxyTables {
            layers: self.layers.iter().map(|l| l.name.clone()).collect(),
            linetypes: self.linetypes.iter().map(|l| l.name.clone()).filter(|n| !special(n)).collect(),
            styles: self.text_styles.iter().map(|s| (s.name.clone(), s.font.clone())).collect(),
        }
    }

    /// Make what every kept object with proxy graphics draws (its `graphics`), in model space,
    /// the layouts and the blocks; call it once the tables are read. How many objects draw.
    pub fn draw_proxies(&mut self) -> usize {
        let tables = self.proxy_tables();
        let mut budget = MAX_DRAWING_GRAPHICS;
        let mut drawn = 0usize;
        let mut fill = |store: &mut crate::EntityStore| {
            let wanted: Vec<Handle> = store
                .iter()
                .filter(|e| matches!(&e.kind, EntityKind::Unknown(u) if u.graphics.is_empty() && u.graphics_size_group().is_some_and(|(_, n)| n > 0)))
                .map(|e| e.handle)
                .collect();
            for h in wanted {
                if budget == 0 {
                    return;
                }
                store.modify(h, |e| {
                    if let EntityKind::Unknown(u) = &mut e.kind {
                        let mut g = proxy_entities(&u.proxy_graphics_bytes(), &tables, e.handle);
                        g.truncate(budget);
                        budget -= g.len();
                        drawn += usize::from(!g.is_empty());
                        u.graphics = g;
                    }
                });
            }
        };
        fill(&mut self.model);
        for l in self.layouts.iter_mut() {
            fill(&mut l.entities);
        }
        for b in self.blocks.values_mut() {
            let has =
                b.entities.iter().any(|e| matches!(&e.kind, EntityKind::Unknown(u) if u.graphics.is_empty() && u.graphics_size_group().is_some()));
            if has {
                fill(&mut std::sync::Arc::make_mut(b).entities);
            }
        }
        drawn
    }
}

/// Append the bytes of hex string `s`. False on a character that isn't a hex digit.
fn push_hex(out: &mut Vec<u8>, s: &str) -> bool {
    let digits = s.trim().as_bytes();
    for pair in digits.chunks(2) {
        let (Some(&hi), Some(&lo)) = (pair.first(), pair.get(1)) else { return false };
        let (Some(hi), Some(lo)) = (char::from(hi).to_digit(16), char::from(lo).to_digit(16)) else { return false };
        out.push(u8::try_from(hi * 16 + lo).unwrap_or(0));
    }
    true
}

/// The entities the proxy graphics `bytes` draw, all with `handle` (the object's): picking one
/// picks the object.
pub fn proxy_entities(bytes: &[u8], tables: &ProxyTables, handle: Handle) -> Vec<Entity> {
    let bytes = bytes.get(..bytes.len().min(MAX_PROXY_GRAPHICS)).unwrap_or_default();
    let mut r = Decoder {
        tables,
        handle,
        pen: Common { layer: "0".into(), color: Color::ByBlock, linetype: "ByBlock".into(), lineweight: Lineweight::ByBlock, ..Common::default() },
        fill: false,
        matrices: Vec::new(),
        out: Vec::new(),
        vertices: 0,
        faces: 0,
    };
    let mut at = 8usize;
    while let (Some(size), Some(kind)) = (u32_at(bytes, at), u32_at(bytes, at.saturating_add(4))) {
        let size = usize::try_from(size).unwrap_or(usize::MAX);
        if size < 8 || r.out.len() >= MAX_ENTITIES {
            break;
        }
        let Some(data) = bytes.get(at + 8..at.saturating_add(size)) else { break };
        r.chunk(kind, data);
        at = at.saturating_add(size);
    }
    r.out
}

struct Decoder<'a> {
    tables: &'a ProxyTables,
    handle: Handle,
    /// Layer, colour, linetype and lineweight for the entities that follow.
    pen: Common,
    /// Whether polygons and circles that follow are filled (ATTRIBUTE_FILL).
    fill: bool,
    /// Model transforms pushed by PUSH_MATRIX, innermost last (row-major 3x4 of the 4x4).
    matrices: Vec<[f64; 12]>,
    out: Vec<Entity>,
    /// Mesh vertices and faces made so far, against the caps for one object.
    vertices: usize,
    faces: usize,
}

/// A text chunk: position, normal, direction, height, width factor, oblique, string and font file.
struct TextChunk {
    p: Vec3,
    normal: Vec3,
    dir: Vec3,
    height: f64,
    width: f64,
    oblique: f64,
    value: String,
    font: String,
}

impl Decoder<'_> {
    /// Decode one chunk of type `kind`: draw it, or change the pen for what follows.
    fn chunk(&mut self, kind: u32, data: &[u8]) {
        let mut b = Bytes { data, at: 0 };
        match kind {
            // CIRCLE: centre, radius, normal.
            2 => {
                if let (Some(c), Some(r), Some(n)) = (b.point(), b.f64(), b.point()) {
                    let (e1, e2) = plane_axes(n);
                    self.circle_in(c, r, e1, e2);
                }
            }
            // CIRCLE_3P: three points on it.
            3 => {
                if let (Some(p1), Some(p2), Some(p3)) = (b.point(), b.point(), b.point())
                    && let Some(fit) = Fit3::through(p1, p2, p3)
                {
                    self.circle_in(fit.center, fit.radius, fit.e1, fit.e2);
                }
            }
            // CIRCULAR_ARC: centre, radius, normal, start vector, sweep angle (around the normal).
            4 => {
                if let (Some(c), Some(r), Some(n), Some(v), Some(sweep)) = (b.point(), b.f64(), b.point(), b.point(), b.f64()) {
                    self.arc(c, r, n, v, sweep);
                }
            }
            // CIRCULAR_ARC_3P: start, a point on the arc, end.
            5 => {
                if let (Some(p1), Some(p2), Some(p3)) = (b.point(), b.point(), b.point()) {
                    self.arc_3p(p1, p2, p3);
                }
            }
            // POLYLINE and POLYGON: a count, then the points; POLYLINE_WITH_NORMAL: a count, the
            // points and a normal.
            6 | 7 | 32 => {
                let Some(n) = b.u32() else { return };
                let n = usize::try_from(n).unwrap_or(0).min(MAX_VERTICES).min(b.left() / 24);
                let pts: Vec<Vec3> = (0..n).map_while(|_| b.point()).map(|p| self.at(p)).collect();
                self.polyline(pts, kind == 7);
            }
            // MESH: rows and columns of points.
            8 => self.mesh(&mut b),
            // SHELL: points and faces.
            9 => self.shell(&mut b),
            // TEXT: position, normal, direction, height, width factor, oblique, string.
            10 => {
                if let (Some(p), Some(normal), Some(dir), Some(h), Some(w), Some(o)) = (b.point(), b.point(), b.point(), b.f64(), b.f64(), b.f64()) {
                    let value = b.string();
                    self.text(TextChunk { p, normal, dir, height: h, width: w, oblique: o, value, font: String::new() });
                }
            }
            // TEXT2: position, normal, direction, string, length (the characters drawn), raw
            // flag, height, width factor, oblique, tracking, five style flags, font, big font.
            11 => {
                if let (Some(p), Some(normal), Some(dir)) = (b.point(), b.point(), b.point()) {
                    let s = b.string();
                    let value = first_chars(s, b.u32());
                    b.skip(4);
                    if let (Some(h), Some(w), Some(o)) = (b.f64(), b.f64(), b.f64()) {
                        b.skip(8 + 20);
                        let font = b.string();
                        self.text(TextChunk { p, normal, dir, height: h, width: w, oblique: o, value, font });
                    }
                }
            }
            // UNICODE_TEXT: as TEXT with a UTF-16 string.
            36 => {
                if let (Some(p), Some(normal), Some(dir), Some(h), Some(w), Some(o)) = (b.point(), b.point(), b.point(), b.f64(), b.f64(), b.f64()) {
                    let value = b.unicode();
                    self.text(TextChunk { p, normal, dir, height: h, width: w, oblique: o, value, font: String::new() });
                }
            }
            // UNICODE_TEXT2: as TEXT2 with UTF-16 strings, and bold, italic, charset, pitch and
            // the typeface before the font file.
            38 => {
                if let (Some(p), Some(normal), Some(dir)) = (b.point(), b.point(), b.point()) {
                    let s = b.unicode();
                    let value = first_chars(s, b.u32());
                    b.skip(4);
                    if let (Some(h), Some(w), Some(o)) = (b.f64(), b.f64(), b.f64()) {
                        b.skip(8 + 20 + 16);
                        let _typeface = b.unicode();
                        let font = b.unicode();
                        self.text(TextChunk { p, normal, dir, height: h, width: w, oblique: o, value, font });
                    }
                }
            }
            // ATTRIBUTE_COLOR: ACI, 0 ByBlock, 256 ByLayer.
            14 => {
                if let Some(c) = b.u32() {
                    self.pen.color = Color::from_aci(i16::try_from(c).unwrap_or(256));
                }
            }
            // ATTRIBUTE_LAYER: index into the layer table; an index past it, or one of a record
            // without a name, leaves the layer.
            16 => {
                if let Some(name) = b.u32().and_then(|i| self.tables.layers.get(usize::try_from(i).ok()?)).filter(|n| !n.is_empty()) {
                    self.pen.layer = name.clone();
                }
            }
            // ATTRIBUTE_LINETYPE: index into the linetypes other than ByBlock and ByLayer;
            // 32766 is ByBlock, 32767 and anything past the table ByLayer.
            18 => {
                if let Some(i) = b.u32() {
                    self.pen.linetype = match i {
                        32766 => "ByBlock".into(),
                        _ => usize::try_from(i)
                            .ok()
                            .and_then(|i| self.tables.linetypes.get(i))
                            .filter(|n| !n.is_empty())
                            .cloned()
                            .unwrap_or_else(|| "ByLayer".into()),
                    };
                }
            }
            // ATTRIBUTE_FILL: a trait like the colour, in force until the next one: 1 fills the
            // polygons and circles that follow, 2 (and anything else) doesn't (kAcGiFillAlways,
            // kAcGiFillNever).
            20 => {
                if let Some(f) = b.u32() {
                    self.fill = f == 1;
                }
            }
            // ATTRIBUTE_TRUE_COLOR: a colour with its method in the top byte.
            22 => {
                if let Some(v) = b.u32() {
                    self.pen.color = match v >> 24 {
                        0xC0 => Color::ByLayer,
                        0xC1 => Color::ByBlock,
                        0xC2 => Color::True(Rgb::from_u32(v & 0x00FF_FFFF)),
                        0xC3 => Color::from_aci(i16::try_from(v & 0xFF).unwrap_or(7)),
                        _ => self.pen.color,
                    };
                }
            }
            // ATTRIBUTE_LINEWEIGHT: hundredths of a millimetre, or -1 ByLayer, -2 ByBlock,
            // -3 the default.
            23 => {
                if let Some(v) = b.i32() {
                    self.pen.lineweight = Lineweight::from_dxf(i16::try_from(v).unwrap_or(-1));
                }
            }
            // ATTRIBUTE_LTSCALE.
            24 => {
                if let Some(s) = b.f64().filter(|s| s.is_finite() && *s > 0.0) {
                    self.pen.ltscale = s;
                }
            }
            // ATTRIBUTE_THICKNESS: not drawn (the outline is).
            // PUSH_MATRIX, PUSH_MATRIX2: a 4x4 model transform for what follows; POP_MATRIX.
            29 | 30 => {
                let m: Vec<f64> = (0..16).map_while(|_| b.f64()).collect();
                if let Some(m) = m.get(..12).and_then(|m| <[f64; 12]>::try_from(m).ok())
                    && m.iter().all(|x| x.is_finite())
                    && self.matrices.len() < MAX_MATRICES
                {
                    self.matrices.push(m);
                }
            }
            31 => {
                self.matrices.pop();
            }
            _ => {}
        }
    }

    /// Add an entity drawn with the current pen (up to [`MAX_ENTITIES`]).
    fn push(&mut self, kind: EntityKind) {
        if self.out.len() < MAX_ENTITIES {
            self.out.push(Entity { handle: self.handle, common: self.pen.clone(), kind });
        }
    }

    /// `p` through the pushed matrices, innermost first.
    fn at(&self, p: Vec3) -> Vec3 {
        let mut p = p;
        for m in self.matrices.iter().rev() {
            p = Vec3::new(
                m[0] * p.x + m[1] * p.y + m[2] * p.z + m[3],
                m[4] * p.x + m[5] * p.y + m[6] * p.z + m[7],
                m[8] * p.x + m[9] * p.y + m[10] * p.z + m[11],
            );
        }
        p
    }

    /// Direction `v` through the pushed matrices' linear parts, innermost first.
    fn linear(&self, v: Vec3) -> Vec3 {
        let mut v = v;
        for m in self.matrices.iter().rev() {
            v = Vec3::new(m[0] * v.x + m[1] * v.y + m[2] * v.z, m[4] * v.x + m[5] * v.y + m[6] * v.z, m[8] * v.x + m[9] * v.y + m[10] * v.z);
        }
        v
    }

    /// The circle of radius `r` around `c` in the plane of the unit vectors `e1` and `e2`,
    /// through the pushed matrices. While ATTRIBUTE_FILL is on, a solid hatch under it: AutoCAD
    /// draws a filled shape's outline too, with its lineweight.
    fn circle_in(&mut self, c: Vec3, r: f64, e1: Vec3, e2: Vec3) {
        use std::f64::consts::TAU;
        let (at, u, v) = (self.at(c), self.linear(e1) * r, self.linear(e2) * r);
        if !(r.is_finite() && r > 0.0 && at.is_finite() && u.is_finite() && v.is_finite()) {
            return;
        }
        if !flat(u, v) {
            return self.curve3d(at, u, v, 0.0, TAU, true);
        }
        let (u2, v2) = (u.xy(), v.xy());
        match round(u2, v2) {
            Some(r) => {
                if self.fill {
                    // Two half-circle arcs (bulge 1).
                    let side = |p: Vec2| PolyVertex { p, bulge: 1.0, start_width: 0.0, end_width: 0.0 };
                    self.solid(vec![side(at.xy() + Vec2::new(r, 0.0)), side(at.xy() - Vec2::new(r, 0.0))], at.z);
                }
                self.push(EntityKind::Circle(Circle { center: at, radius: r }));
            }
            None => match ellipse(at, u2, v2, 0.0, TAU) {
                Some(e) => {
                    if self.fill {
                        // Bulges draw circular arcs only: the fill follows the ellipse in 72
                        // straight sides, finer than a plotted pixel at the sizes proxies use.
                        let side = |i: usize| {
                            let a = TAU * i as f64 / CIRCLE_SIDES as f64;
                            PolyVertex { p: at.xy() + u2 * a.cos() + v2 * a.sin(), bulge: 0.0, start_width: 0.0, end_width: 0.0 }
                        };
                        self.solid((0..CIRCLE_SIDES).map(side).collect(), at.z);
                    }
                    self.push(EntityKind::Ellipse(e));
                }
                None => self.curve3d(at, u, v, 0.0, TAU, true),
            },
        }
    }

    /// An arc around `c` from the direction `start`, turned by `sweep` around `normal`.
    fn arc(&mut self, c: Vec3, r: f64, normal: Vec3, start: Vec3, sweep: f64) {
        let n = normal.normalized();
        let n = if n == Vec3::ZERO { Vec3::Z } else { n };
        // The start direction laid into the arc's plane.
        let e1 = (start - n * start.dot(n)).normalized();
        if !(r.is_finite() && r > 0.0 && sweep.is_finite() && sweep != 0.0) || e1 == Vec3::ZERO {
            return;
        }
        let e2 = n.cross(e1);
        if sweep.abs() >= std::f64::consts::TAU - 1e-9 {
            return self.circle_in(c, r, e1, e2);
        }
        let (a0, a1) = if sweep > 0.0 { (0.0, sweep) } else { (sweep, 0.0) };
        self.arc_between(c, r, e1, e2, a0, a1);
    }

    /// The arc of radius `r` around `c` from angle `a0` to `a1` (`a0 < a1`, from `e1` towards
    /// `e2`, the unit vectors of its plane), through the pushed matrices: an arc in a plane
    /// parallel to XY where they keep it round, an elliptical arc where they don't, a 3D polyline
    /// in any other plane.
    fn arc_between(&mut self, c: Vec3, r: f64, e1: Vec3, e2: Vec3, a0: f64, a1: f64) {
        let (at, u, v) = (self.at(c), self.linear(e1) * r, self.linear(e2) * r);
        if !(at.is_finite() && u.is_finite() && v.is_finite()) {
            return;
        }
        if !flat(u, v) {
            return self.curve3d(at, u, v, a0, a1, false);
        }
        let (u2, v2) = (u.xy(), v.xy());
        let on = |a: f64| at.xy() + u2 * a.cos() + v2 * a.sin();
        if round(u2, v2).is_some() {
            return self.arc_through(on(a0), on((a0 + a1) / 2.0), on(a1), at.z);
        }
        match ellipse(at, u2, v2, a0, a1) {
            Some(e) => self.push(EntityKind::Ellipse(e)),
            None => self.curve3d(at, u, v, a0, a1, false),
        }
    }

    /// The arc from `p1` through `p2` to `p3`, chunk coordinates: fitted in the plane of the
    /// three points and drawn through the pushed matrices.
    fn arc_3p(&mut self, p1: Vec3, p2: Vec3, p3: Vec3) {
        let Some(fit) = Fit3::through(p1, p2, p3) else {
            let (a, b) = (self.at(p1), self.at(p3));
            return self.polyline(vec![a, b], false);
        };
        let (a1, a2, a3) = (fit.angle(p1), fit.angle(p2), fit.angle(p3));
        let ccw = |from: f64, to: f64| (to - from).rem_euclid(std::f64::consts::TAU);
        // Counter-clockwise from p1 to p3 when p2 lies on that way, else from p3 to p1.
        let (from, sweep) = if ccw(a1, a2) <= ccw(a1, a3) { (a1, ccw(a1, a3)) } else { (a3, ccw(a3, a1)) };
        self.arc_between(fit.center, fit.radius, fit.e1, fit.e2, from, from + sweep);
    }

    /// The arc from `p1` through `p2` to `p3` in the plane at height `z`.
    fn arc_through(&mut self, p1: Vec2, p2: Vec2, p3: Vec2, z: f64) {
        let Some(c) = draftcraft_geom::Circle::from_3_points(p1, p2, p3).filter(|c| c.radius > 0.0 && c.radius.is_finite()) else {
            return self.polyline(vec![p1.to3(z), p3.to3(z)], false);
        };
        let ang = |p: Vec2| (p.y - c.center.y).atan2(p.x - c.center.x);
        let (a1, a2, a3) = (ang(p1), ang(p2), ang(p3));
        let ccw = |from: f64, to: f64| (to - from).rem_euclid(std::f64::consts::TAU);
        // Counter-clockwise from p1 to p3 when p2 lies on that way, else from p3 to p1.
        let (start, end) = if ccw(a1, a2) <= ccw(a1, a3) { (a1, a3) } else { (a3, a1) };
        self.push(EntityKind::Arc(Arc { center: c.center.to3(z), radius: c.radius, start, end }));
    }

    /// The curve `c + u·cos a + v·sin a` for `a` from `a0` to `a1`, as a 3D polyline (closed for
    /// a whole circle): a circle or arc in a plane that isn't parallel to XY.
    fn curve3d(&mut self, c: Vec3, u: Vec3, v: Vec3, a0: f64, a1: f64, closed: bool) {
        use std::f64::consts::TAU;
        let sweep = (a1 - a0).clamp(0.0, TAU);
        let sides = ((sweep / TAU * CIRCLE_SIDES as f64).ceil() as usize).clamp(2, CIRCLE_SIDES);
        let last = if closed { sides - 1 } else { sides };
        let points: Vec<Vec3> = (0..=last)
            .map(|i| {
                let a = a0 + sweep * i as f64 / sides as f64;
                c + u * a.cos() + v * a.sin()
            })
            .collect();
        if points.iter().all(|p| p.is_finite()) {
            self.push(EntityKind::Polyline3d(Polyline3d { points, closed }));
        }
    }

    /// A polyline, or a closed polygon: a line for two points, a polyline at its height when all
    /// its points are at one, a 3D polyline otherwise. A polygon parallel to XY is on a solid
    /// hatch while ATTRIBUTE_FILL is on (the outline is drawn too, as for a circle).
    fn polyline(&mut self, pts: Vec<Vec3>, polygon: bool) {
        if pts.iter().any(|p| !p.is_finite()) || pts.is_empty() {
            return;
        }
        let z = pts.first().map_or(0.0, |p| p.z);
        let level = pts.iter().all(|p| p.z == z);
        let vertex = |p: &Vec3| PolyVertex { p: p.xy(), bulge: 0.0, start_width: 0.0, end_width: 0.0 };
        if polygon && level && self.fill && pts.len() >= 3 {
            self.solid(pts.iter().map(vertex).collect(), z);
        }
        match pts.as_slice() {
            [a, b] if !polygon => self.push(EntityKind::Line(Line { a: *a, b: *b })),
            _ if level => {
                let vertices = pts.iter().map(vertex).collect();
                self.push(EntityKind::LwPolyline(LwPolyline { vertices, closed: polygon, const_width: 0.0, elevation: z, plinegen: false }));
            }
            _ => self.push(EntityKind::Polyline3d(Polyline3d { points: pts, closed: polygon })),
        }
    }

    /// A solid hatch with the one boundary `vertices` at height `z`.
    fn solid(&mut self, vertices: Vec<PolyVertex>, z: f64) {
        // At the cap the fill gives way to the outline that follows it: a shape left with only
        // its fill couldn't be picked or snapped to.
        if self.out.len() + 1 >= MAX_ENTITIES {
            return;
        }
        self.push(EntityKind::Hatch(Hatch {
            pattern: "SOLID".into(),
            solid: true,
            loops: vec![HatchLoop { vertices, edges: Vec::new(), outer: true, sources: Vec::new() }],
            scale: 1.0,
            angle: 0.0,
            associative: false,
            style: 0,
            elevation: z,
            gradient: None,
            origin: Vec2::ZERO,
            background: None,
            pattern_lines: Vec::new(),
        }));
    }

    /// Whether `n` more mesh vertices and `f` more faces fit the caps for one object, counting
    /// them if they do.
    fn take_mesh(&mut self, n: usize, f: usize) -> bool {
        let (v, fc) = (self.vertices.saturating_add(n), self.faces.saturating_add(f));
        if v > MAX_VERTICES || fc > MAX_FACES {
            return false;
        }
        (self.vertices, self.faces) = (v, fc);
        true
    }

    /// MESH: rows and columns of points, each four neighbours a face. The edge, face and vertex
    /// data that may follow (colours, markers, normals) is not drawn.
    fn mesh(&mut self, b: &mut Bytes) {
        let (Some(rows), Some(cols)) = (b.u32(), b.u32()) else { return };
        let (Ok(rows), Ok(cols)) = (usize::try_from(rows), usize::try_from(cols)) else { return };
        let Some(n) = rows.checked_mul(cols).filter(|n| *n <= MAX_VERTICES && *n <= b.left() / 24) else { return };
        if rows < 2 || cols < 2 {
            let pts: Vec<Vec3> = (0..n).map_while(|_| b.point()).map(|p| self.at(p)).collect();
            return self.polyline(pts, false);
        }
        let vertices: Vec<Vec3> = (0..n).map_while(|_| b.point()).map(|p| self.at(p)).collect();
        if vertices.len() != n || !self.take_mesh(n, (rows - 1) * (cols - 1)) {
            return;
        }
        let index = |r: usize, c: usize| i32::try_from(r * cols + c + 1).unwrap_or(0);
        let mut faces = Vec::with_capacity((rows - 1) * (cols - 1));
        for r in 0..rows - 1 {
            for c in 0..cols - 1 {
                faces.push([index(r, c), index(r, c + 1), index(r + 1, c + 1), index(r + 1, c)]);
            }
        }
        self.push(EntityKind::PolyfaceMesh(PolyfaceMesh { vertices, faces }));
    }

    /// SHELL: the points, then the face list: for each face its number of points and their
    /// indices (a negative number is a hole in the face before, not drawn). Then the edge, face
    /// and vertex data, each a flag word and the lists it announces; the edges' and faces'
    /// visibility is taken when the data reads to the chunk's end exactly, and left alone
    /// (everything drawn) otherwise.
    fn shell(&mut self, b: &mut Bytes) {
        let Some(n) = b.u32().and_then(|n| usize::try_from(n).ok()).filter(|n| *n <= MAX_VERTICES && *n <= b.left() / 24) else { return };
        let vertices: Vec<Vec3> = (0..n).map_while(|_| b.point()).map(|p| self.at(p)).collect();
        if vertices.len() != n {
            return;
        }
        let Some(entries) = b.u32().and_then(|e| usize::try_from(e).ok()).filter(|e| *e <= MAX_FACES && *e <= b.left() / 4) else { return };
        let list: Vec<i32> = (0..entries).map_while(|_| b.i32()).collect();
        // Each loop: (is a hole, its point indices).
        let mut loops: Vec<(bool, Vec<usize>)> = Vec::new();
        let mut at = 0usize;
        while let Some(&count) = list.get(at) {
            at += 1;
            let k = usize::try_from(count.unsigned_abs()).unwrap_or(usize::MAX);
            let Some(ix) = list.get(at..at.saturating_add(k)) else { break };
            at += k;
            let ix: Option<Vec<usize>> = ix.iter().map(|i| usize::try_from(*i).ok().filter(|i| *i < n)).collect();
            match ix {
                Some(ix) if k > 0 => loops.push((count < 0, ix)),
                _ => loops.push((count < 0, Vec::new())),
            }
        }
        let (edges, face_count) = (loops.iter().map(|(_, ix)| ix.len()).sum::<usize>(), loops.iter().filter(|(hole, _)| !hole).count());
        let (edge_seen, face_seen) = trailing_visibility(b, edges, face_count, n).unwrap_or_default();
        let mut faces: Vec<[i32; 4]> = Vec::new();
        let (mut edge, mut face) = (0usize, 0usize);
        for (hole, ix) in &loops {
            let first_edge = edge;
            edge += ix.len();
            if *hole {
                continue;
            }
            let shown = face_seen.get(face).is_none_or(|v| *v != 0);
            face += 1;
            if !shown || ix.len() < 3 {
                continue;
            }
            // The edge from point i to the next shows unless its visibility says it doesn't.
            let edge_shows = |i: usize| edge_seen.get(first_edge + i).is_none_or(|v| *v != 0);
            fan(ix, &edge_shows, &mut faces);
        }
        if faces.is_empty() || !self.take_mesh(n, faces.len()) {
            return;
        }
        self.push(EntityKind::PolyfaceMesh(PolyfaceMesh { vertices, faces }));
    }

    /// A single-line text in a plane parallel to XY, its style the first one whose font file the
    /// chunk names. Text in another plane isn't drawn.
    fn text(&mut self, t: TextChunk) {
        let TextChunk { p, normal, dir, height, width, oblique, value, font } = t;
        let n = self.linear(normal).normalized();
        let dir_w = self.linear(dir);
        if value.is_empty() || n.z.abs() < 1.0 - 1e-6 || dir_w.xy().len() < 1e-12 {
            return;
        }
        // The text's up direction, for the height the matrices give it.
        let up = normal.normalized().cross(dir.normalized());
        let height = height * self.linear(up).len();
        let at = self.at(p);
        if !(height.is_finite() && height > 0.0 && at.is_finite()) {
            return;
        }
        let rotation = dir_w.y.atan2(dir_w.x);
        let stem = |f: &str| f.trim().rsplit(['/', '\\']).next().unwrap_or_default().split('.').next().unwrap_or_default().to_ascii_lowercase();
        let font = font.as_str();
        let style = self
            .tables
            .styles
            .iter()
            .find(|(_, f)| !font.is_empty() && stem(f) == stem(font))
            .map(|(n, _)| n.clone())
            .unwrap_or_else(|| "Standard".into());
        self.push(EntityKind::Text(Text {
            insert: at,
            align_pt: None,
            height,
            value,
            rotation,
            width_factor: if width.is_finite() && width > 0.0 { width } else { 1.0 },
            oblique: if oblique.is_finite() { oblique } else { 0.0 },
            style,
            halign: Default::default(),
            valign: Default::default(),
            backwards: false,
            upside_down: n.z < 0.0,
        }));
    }
}

/// A face of points `ix` (indices into the shell's points) as polyface faces: itself when it has
/// three or four points, else a fan of triangles from its first point whose inner sides are
/// hidden. A face side `i` (point `i` to the next) is hidden when `shows(i)` says so.
fn fan(ix: &[usize], shows: &dyn Fn(usize) -> bool, out: &mut Vec<[i32; 4]>) {
    // A polyface index is 1-based; negative hides the side that starts at it.
    let mark = |i: usize, visible: bool| {
        let n = i32::try_from(i.saturating_add(1)).unwrap_or(i32::MAX);
        if visible { n } else { -n }
    };
    let count = ix.len();
    let at = |k: usize| ix.get(k).copied().unwrap_or(0);
    match count {
        3 => out.push([mark(at(0), shows(0)), mark(at(1), shows(1)), mark(at(2), shows(2)), 0]),
        4 => out.push([mark(at(0), shows(0)), mark(at(1), shows(1)), mark(at(2), shows(2)), mark(at(3), shows(3))]),
        _ => {
            for k in 1..count - 1 {
                // Sides of the triangle (0, k, k + 1): 0→k is the face's own side only for k = 1,
                // k→k+1 always is, k+1→0 only for the last triangle.
                let first = k == 1 && shows(0);
                let last = k == count - 2 && shows(count - 1);
                out.push([mark(at(0), first), mark(at(k), shows(k)), mark(at(k + 1), last), 0]);
            }
        }
    }
}

/// The edge and face visibility lists of a shell's trailing data (edge data, face data, vertex
/// data), when it reads to the chunk's end exactly (up to its padding); `None` otherwise. Edge
/// flags: colours 1, layers 2, linetypes 4, markers 8, visibility 16; face flags: colours 1,
/// layers 2, markers 4, normals 8, visibility 16; vertex flags: normals 1, orientation 2.
fn trailing_visibility(b: &Bytes, edges: usize, faces: usize, vertices: usize) -> Option<(Vec<u32>, Vec<u32>)> {
    let mut r = Bytes { data: b.data, at: b.at };
    let list = |r: &mut Bytes, n: usize, words: usize| -> Option<Vec<u32>> {
        let len = n.checked_mul(words)?;
        if len > r.left() / 4 {
            return None;
        }
        (0..len).map(|_| r.u32()).collect()
    };
    let edge_flags = r.u32()?;
    if edge_flags > 31 {
        return None;
    }
    let mut edge_seen = Vec::new();
    for bit in [1, 2, 4, 8, 16] {
        if edge_flags & bit != 0 {
            let v = list(&mut r, edges, 1)?;
            if bit == 16 {
                edge_seen = v;
            }
        }
    }
    let face_flags = r.u32()?;
    if face_flags > 31 {
        return None;
    }
    let mut face_seen = Vec::new();
    for bit in [1, 2, 4, 8, 16] {
        if face_flags & bit != 0 {
            let v = list(&mut r, faces, if bit == 8 { 6 } else { 1 })?;
            if bit == 16 {
                face_seen = v;
            }
        }
    }
    let vertex_flags = r.u32()?;
    if vertex_flags > 3 {
        return None;
    }
    if vertex_flags & 1 != 0 {
        list(&mut r, vertices, 6)?;
    }
    if vertex_flags & 2 != 0 {
        r.u32()?;
    }
    (r.left() < 4).then_some((edge_seen, face_seen))
}

/// Unit vectors of the plane with normal `n`, by the arbitrary axis algorithm (X and Y for +Z).
fn plane_axes(n: Vec3) -> (Vec3, Vec3) {
    let n = n.normalized();
    if n == Vec3::ZERO {
        return (X, Y);
    }
    let e1 = if n.x.abs() < 1.0 / 64.0 && n.y.abs() < 1.0 / 64.0 { Y.cross(n) } else { Vec3::Z.cross(n) }.normalized();
    (e1, n.cross(e1))
}

/// Whether a circle with the radius vectors `u` and `v` lies in a plane parallel to XY.
fn flat(u: Vec3, v: Vec3) -> bool {
    let tol = 1e-9 * u.len().max(v.len());
    u.z.abs() <= tol && v.z.abs() <= tol
}

/// The first `length` characters of `s`: a text chunk may carry more text than it draws (the
/// rest of a note, drawn by the chunks after it). No length, or one past the end, keeps it all.
fn first_chars(s: String, length: Option<u32>) -> String {
    match length.and_then(|n| usize::try_from(n).ok()) {
        Some(n) if n > 0 && n < s.chars().count() => s.chars().take(n).collect(),
        _ => s,
    }
}

/// The radius of the circle with conjugate radii `u` and `v` when they are one: as long as each
/// other and at right angles (a matrix that turns, mirrors and scales evenly).
fn round(u: Vec2, v: Vec2) -> Option<f64> {
    let (lu, lv) = (u.len(), v.len());
    let tol = 1e-9 * lu.max(lv);
    ((lu - lv).abs() <= tol && u.dot(v).abs() <= tol * lu.max(lv) && lu.is_finite() && lu > 0.0).then_some(lu)
}

/// The ellipse `c + u·cos a + v·sin a` for `a` from `a0` to `a1` (counter-clockwise in the
/// parameter): its axes from the conjugate radii `u` and `v`, the arc carried over to the
/// ellipse's own parameter (counter-clockwise from its major axis).
fn ellipse(c: Vec3, u: Vec2, v: Vec2, a0: f64, a1: f64) -> Option<Ellipse> {
    use std::f64::consts::{FRAC_PI_2, TAU};
    // c + u·cos a + v·sin a = c + p·cos(a − t) + q·sin(a − t): p and q at right angles.
    let t = 0.5 * (2.0 * u.dot(v)).atan2(u.len2() - v.len2());
    let p = u * t.cos() + v * t.sin();
    let q = v * t.cos() - u * t.sin();
    // The ellipse turns counter-clockwise with its parameter only when q is p turned left;
    // a mirroring matrix reverses it.
    let mirrored = p.cross(q) < 0.0;
    let q = if mirrored { -q } else { q };
    let (mut s0, mut s1) = if mirrored { (t - a1, t - a0) } else { (a0 - t, a1 - t) };
    // The major axis is the longer of p and q.
    let (major, minor) = if q.len() > p.len() {
        s0 -= FRAC_PI_2;
        s1 -= FRAC_PI_2;
        (q, p.len())
    } else {
        (p, q.len())
    };
    let ratio = minor / major.len();
    if !(c.is_finite() && major.is_finite() && major.len() > 0.0 && ratio.is_finite() && ratio > 1e-9) {
        return None;
    }
    let full = (a1 - a0) >= TAU - 1e-9;
    let (start, end) = if full { (0.0, TAU) } else { (s0.rem_euclid(TAU), s1.rem_euclid(TAU)) };
    Some(Ellipse { center: c, major: major.to3(0.0), ratio, start, end })
}

const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;

/// The circle through three points in space: its centre, radius and the unit vectors `e1`, `e2`
/// of its plane. For points of equal `z` they are X and Y, so angles are the chunk's.
struct Fit3 {
    center: Vec3,
    radius: f64,
    e1: Vec3,
    e2: Vec3,
}

impl Fit3 {
    /// The fit, if the points aren't on one line (relative to the triangle's size, so it holds at
    /// any scale).
    fn through(p1: Vec3, p2: Vec3, p3: Vec3) -> Option<Fit3> {
        let (u, v) = (p2 - p1, p3 - p1);
        let w = u.cross(v);
        let w2 = w.dot(w);
        if !(w2.is_finite() && w.len() > 1e-12 * (u.len() * v.len()) && w2 > 0.0) {
            return None;
        }
        // The centre in point-relative coordinates: ((|u|² v − |v|² u) × w) / (2 |w|²).
        let center = p1 + (v * u.dot(u) - u * v.dot(v)).cross(w) * (0.5 / w2);
        let radius = (p1 - center).len();
        // The plane's normal towards +Z (which way the arc turns comes from the middle point), and
        // X (or Y) laid into the plane.
        let up = if w.z < 0.0 { -1.0 } else { 1.0 };
        let n = w * (up / w.len());
        let along = |a: Vec3| a - n * a.dot(n);
        let e1 = if along(X).len() > 1e-6 { along(X).normalized() } else { along(Y).normalized() };
        let e2 = n.cross(e1);
        (center.is_finite() && radius.is_finite() && radius > 0.0 && e2.is_finite()).then_some(Fit3 { center, radius, e1, e2 })
    }

    /// The angle of `p` around the centre, from `e1` towards `e2`.
    fn angle(&self, p: Vec3) -> f64 {
        let d = p - self.center;
        d.dot(self.e2).atan2(d.dot(self.e1))
    }
}

/// The little-endian u32 at `at`, if `bytes` holds one there.
fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    bytes.get(at..at.checked_add(4)?).and_then(|b| b.try_into().ok()).map(u32::from_le_bytes)
}

/// A reader over one chunk's data. Strings are padded to four bytes.
struct Bytes<'a> {
    data: &'a [u8],
    at: usize,
}

impl Bytes<'_> {
    /// The next `n` bytes, if there are that many.
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let s = self.data.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(s)
    }
    /// How many bytes are left.
    fn left(&self) -> usize {
        self.data.len().saturating_sub(self.at)
    }
    /// Pass over `n` bytes (reads after the end then find nothing).
    fn skip(&mut self, n: usize) {
        self.at = self.at.saturating_add(n);
    }
    /// A little-endian u32.
    fn u32(&mut self) -> Option<u32> {
        self.take(4).and_then(|b| b.try_into().ok()).map(u32::from_le_bytes)
    }
    /// A little-endian i32.
    fn i32(&mut self) -> Option<i32> {
        self.take(4).and_then(|b| b.try_into().ok()).map(i32::from_le_bytes)
    }
    /// A little-endian double.
    fn f64(&mut self) -> Option<f64> {
        self.take(8).and_then(|b| b.try_into().ok()).map(f64::from_le_bytes)
    }
    /// Three doubles, if all are finite.
    fn point(&mut self) -> Option<Vec3> {
        let p = Vec3::new(self.f64()?, self.f64()?, self.f64()?);
        p.is_finite().then_some(p)
    }
    /// Move on to the next multiple of four bytes, where padded strings end.
    fn align(&mut self) {
        self.at = self.at.saturating_add((4 - self.at % 4) % 4);
    }
    /// A zero-terminated string in the drawing's code page; bytes above 0x7F as Latin-1.
    fn string(&mut self) -> String {
        let rest = self.data.get(self.at..).unwrap_or_default();
        let end = rest.iter().position(|&c| c == 0).unwrap_or(rest.len());
        let s: String = rest.iter().take(end).map(|&c| char::from(c)).collect();
        self.at = self.at.saturating_add(end + 1);
        self.align();
        s
    }
    /// A UTF-16 string ended by a zero code unit.
    fn unicode(&mut self) -> String {
        let rest = self.data.get(self.at..).unwrap_or_default();
        let (pairs, _) = rest.as_chunks::<2>();
        let units: Vec<u16> = pairs.iter().map(|&p| u16::from_le_bytes(p)).take_while(|&u| u != 0).collect();
        self.at = self.at.saturating_add(units.len() * 2 + 2);
        self.align();
        String::from_utf16_lossy(&units)
    }
}

/// Proxy graphics in a record's groups, as a DXF file holds them: the size (92) and the bytes
/// in 310 groups of up to 127 bytes. For the readers that build an ACAD_PROXY_ENTITY.
pub fn proxy_graphics_tags(bytes: &[u8]) -> Vec<RawTag> {
    let mut out = vec![RawTag { code: 92, value: bytes.len().to_string() }];
    out.extend(bytes.chunks(127).map(|c| RawTag { code: 310, value: c.iter().map(|b| format!("{b:02X}")).collect() }));
    out
}

#[cfg(test)]
mod tests;
