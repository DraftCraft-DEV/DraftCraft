//! Drawing → DXF (AC1015 / R2000 structure, readable by every DXF consumer since 2000). Later
//! versions keep that structure and differ in `$ACADVER`, from 2004 in CLASS instance counts and
//! the newer DIMSTYLE groups, and from 2007 in UTF-8 text (the caller picks the text encoding) and
//! MULTILEADER entities (older files get LEADER + MTEXT).

use std::collections::HashMap;

use draftcraft_color::Color;
use draftcraft_doc::{
    AssocSnap, Attrib, Block, Common, DimAssoc, DimKind, DimStyle, Dimension, Drawing, Entity, EntityKind, EntityStore, Gradient, Group, HAlign,
    HVal, Handle, Hatch, Insert, Layout, Leader, Line, Lineweight, LwPolyline, MLeader, MLeaderStyle, MText, PageSetup, Point, Solid, Space, Table,
    TableStyle, Text, Transparency, Ucs, VAlign, VportConfig, VportTile,
};
use draftcraft_dxf::{Tag, Version};
use draftcraft_geom::{Bounds2, Vec2, Vec3};

use crate::dxf_ext::{self, DimVal, K};

mod assoc;
mod blocks;
mod common;
mod ctx;
mod entity;
mod header;
mod layout;
mod objects;
mod sections;

#[cfg(test)]
pub(crate) use assoc::polyline_vertex_ref;
pub(crate) use blocks::is_generated_arrow;
#[cfg(test)]
pub(crate) use blocks::table_block_entities;
use ctx::Ctx;
use entity::entity;
pub(crate) use header::code_page;
use sections::tags_for;

struct W {
    t: Vec<Tag>,
    next: u64,
    /// Upper-case plot style name → its `ACDBPLACEHOLDER` handle (group 390 of layers and objects).
    pstyles: HashMap<String, String>,
    /// Upper-case layer name → its LAYER table record handle (group 331/341 of viewports).
    layers: HashMap<String, String>,
    /// Upper-case UCS name → its UCS table record handle (group 345 of layouts and viewports).
    ucss: HashMap<String, String>,
    /// Active VPORT group-345 tags (their index in `t`) waiting for the handle of the named UCS
    /// (upper case) they refer to, filled in after the UCS table is written.
    vport_ucs: Vec<(usize, String)>,
    /// Persistent reactors of source geometry: the associative hatches and DIMASSOC objects
    /// that follow it (groups `{ACAD_REACTORS 330 …}`).
    reactors: HashMap<Handle, Vec<String>>,
    /// Handles at or above `next` that entities of the drawing already hold (the geometry of a
    /// dimension block kept from the file read), which new records must not get.
    taken: std::collections::HashSet<u64>,
}

/// An entity's `AcDbEntity` marker and property groups as this writer writes them (layer,
/// linetype, colour, lineweight, linetype scale, visibility, transparency), for an entity saved as
/// groups of its own: a 3D solid or region saved as AutoCAD's 3DSOLID or REGION (`solid_acis`).
/// A named plot style is left out (its placeholder's handle is the writer's).
#[cfg(feature = "solids")]
pub(crate) fn property_groups(c: &Common) -> Vec<draftcraft_doc::RawTag> {
    let mut w = W {
        t: vec![Tag::s(100, "AcDbEntity")],
        next: 0,
        pstyles: HashMap::new(),
        layers: HashMap::new(),
        ucss: HashMap::new(),
        vport_ucs: Vec::new(),
        reactors: HashMap::new(),
        taken: std::collections::HashSet::new(),
    };
    common::entity_props(&mut w, c);
    w.t.iter().map(|t| draftcraft_doc::RawTag { code: t.code, value: t.str() }).collect()
}

impl W {
    fn s(&mut self, c: i32, v: impl Into<String>) {
        self.t.push(Tag::s(c, v));
    }
    fn f(&mut self, c: i32, v: f64) {
        self.t.push(Tag::f(c, v));
    }
    fn i(&mut self, c: i32, v: i64) {
        self.t.push(Tag::i(c, v));
    }
    fn p(&mut self, c: i32, p: Vec3) {
        self.f(c, p.x);
        self.f(c + 10, p.y);
        self.f(c + 20, p.z);
    }
    fn p2(&mut self, c: i32, p: Vec2) {
        self.f(c, p.x);
        self.f(c + 10, p.y);
    }
    fn h(&mut self) -> String {
        format!("{:X}", self.next_handle())
    }
    /// A new handle for a record the drawing doesn't hold (as [`W::h`]).
    ///
    /// Skips every handle an entity holds, and off the top of the range goes on at the bottom of
    /// the reserved band above [`draftcraft_doc::HANDLE_LIMIT`] instead of repeating the last
    /// handle: a file whose own handles sit near the top would otherwise be written with
    /// structural records sharing one handle (#913).
    fn next_handle(&mut self) -> u64 {
        let step = |h: u64| h.checked_add(1).unwrap_or(draftcraft_doc::HANDLE_LIMIT);
        let mut left = self.taken.len();
        while left > 0 && self.taken.contains(&self.next) {
            self.next = step(self.next);
            left -= 1;
        }
        let h = self.next;
        self.next = step(self.next);
        h
    }
    /// A `102 {NAME` … `102 }` group of handles.
    fn group(&mut self, name: &str, code: i32, handles: &[&str]) {
        self.s(102, format!("{{{name}"));
        for h in handles {
            self.s(code, *h);
        }
        self.s(102, "}");
    }
    /// A dimension variable as a group (DIMSTYLE records) or as an xdata value (DSTYLE).
    fn dimval(&mut self, code: i32, v: DimVal, xdata: bool) {
        match v {
            DimVal::Real(x) => self.f(if xdata { 1040 } else { code }, x),
            DimVal::Int(i) => self.i(if xdata { 1070 } else { code }, i),
            DimVal::Str(t) => {
                if xdata || !t.is_empty() {
                    self.s(if xdata { 1000 } else { code }, t);
                }
            }
            DimVal::Handle(h) => {
                if xdata {
                    self.s(1005, h);
                } else if h != "0" {
                    self.s(code, h);
                }
            }
        }
    }
    fn xdata(&mut self, tags: Vec<Tag>) {
        self.t.extend(tags);
    }
}

/// Write a drawing as ASCII DXF.
/// The drawing as R2000 ASCII DXF.
pub fn write(d: &Drawing) -> String {
    draftcraft_dxf::write_ascii(&tags(d, Version::R2000))
}

/// The drawing's DXF tags, declaring `version` in `$ACADVER`.
pub fn tags(d: &Drawing, version: Version) -> Vec<Tag> {
    #[cfg(feature = "solids")]
    let d = &*crate::solid_acis::for_saving(d, version);
    let d = &*crate::xrecords::lower(d);
    tags_for(d, version, version, version < Version::R2004)
}

/// The drawing as R2000 ASCII DXF with every solid in its interim file form (the meshes and the
/// record), as a solid the ACIS writer can't write is saved.
#[cfg(all(test, feature = "solids"))]
pub(crate) fn write_interim(d: &Drawing) -> String {
    draftcraft_dxf::write_ascii(&tags_for(d, Version::R2000, Version::R2000, true))
}

/// The drawing's records for DraftCraft's own DWG writer ([`crate::dwg::write`]), which encodes
/// each as the DWG object of the same meaning: the entity types are the DWG version's.
pub(crate) fn dwg_records(d: &Drawing, dwg: Version) -> Vec<Tag> {
    #[cfg(feature = "solids")]
    let d = &*crate::solid_acis::for_saving(d, dwg);
    let d = &*crate::xrecords::lower(d);
    tags_for(d, Version::R2000, dwg, false)
}

/// One entity's DXF groups, as the writer stores them, without its `0` group: its type name
/// and the groups of its record (an entity written as several records, a POLYLINE and its
/// VERTEXes, gives its first). Handles of objects outside the entity (owner, styles) are left
/// out. AutoLISP's `entget` is built on it.
pub fn entity_groups(d: &Drawing, e: &Entity) -> (String, Vec<Tag>) {
    let mut w = W {
        t: Vec::new(),
        next: d.handseed.max(0x100).saturating_add(0x1000),
        pstyles: HashMap::new(),
        layers: HashMap::new(),
        ucss: HashMap::new(),
        vport_ucs: Vec::new(),
        reactors: HashMap::new(),
        taken: Default::default(),
    };
    let cx = Ctx { target: Version::R2018, legacy_columns: true, ..Ctx::default() };
    let paper = d.space_of(e.handle).is_some_and(|s| !matches!(s, draftcraft_doc::Space::Model));
    entity(&mut w, d, e, "0", paper, &cx);
    let mut tags = w.t.into_iter();
    let kind = tags.next().filter(|t| t.code == 0).map(|t| t.value.as_str()).unwrap_or_default();
    let mut tags: Vec<Tag> = tags.take_while(|t| t.code != 0).filter(|t| t.code != 330).collect();
    // Strings as AutoLISP sees them: `10^2`, not the file's `10^ 2`.
    crate::dxf_read::mtext_dxf::map_text_groups(&kind, &mut tags, crate::dxf_read::mtext_dxf::decode_line);
    (kind, tags)
}
