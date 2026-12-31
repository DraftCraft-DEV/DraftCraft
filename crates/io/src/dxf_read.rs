//! DXF → Drawing.

use std::collections::{HashMap, HashSet};

use draftcraft_color::{Color, Rgb};
use draftcraft_doc::{
    Arc, AssocSnap, Attrib, AttribModes, AttribProps, Block, Circle, Common, DashElement, DimAssoc, DimKind, DimStyle, Dimension, Drawing, Ellipse,
    Entity, EntityKind, Face3d, Gradient, Group, HAlign, HVal, Handle, Hatch, HatchLoop, Helix, HelixConstrain, Insert, Layer, Layout, Leader, Line,
    Linetype, Lineweight, LwPolyline, MAX_FRAME_CHARS, MLeaderStyle, MText, MultilineAttrib, NamedView, PageSetup, Point, Polyline3d, RawTag,
    RayLine, Solid, Table, TableCell, Text, TextStyle, Tolerance, Transparency, Ucs, Unknown, VAlign, Viewport, VportConfig, VportTile, Wipeout,
};
use draftcraft_dxf::{Tag, record_slices, section_slices};
use draftcraft_geom::{PolyVertex, Spline, Vec2, Vec3};

use crate::{IoError, Result};

mod common;
pub(crate) use common::{ocs_n, transparency_440};
pub(crate) use entities::{SplineParts, helix, level_of, mesh_faces_of, spline_from, table_from};
pub(crate) use hatch::{
    close_loop, default_gradient, hatch_xdata, pattern_lines_from, push_arc, push_ellipse, push_line, push_spline, xdata_gradient,
};
pub(crate) use tables::style_font_of;
pub(crate) use text::mirror_text;

/// Apply a DIMASSOC object, as its DXF groups, to the dimension it names. The DWG reader uses it too.
pub(crate) fn apply_dimassoc(d: &mut Drawing, tags: &[Tag]) {
    dimassoc::dimassoc(d, tags);
}

/// A page setup from the groups of a layout's plot settings. The DWG reader uses it too, so a
/// page setup means the same from either format.
pub(crate) fn page_setup_of(plot: &[Tag]) -> PageSetup {
    objects::page_setup(&common::T(plot))
}

/// A layout's own limits from its groups 10/20 and 11/21, as the DXF reader keeps them.
pub(crate) fn layout_limits_of(layout: &[Tag]) -> Option<(Vec2, Vec2)> {
    document::limits(&common::T(layout))
}

mod dimassoc;
mod document;
pub(crate) use document::draw_order;
mod entities;
mod hatch;
mod objects;
pub(crate) use objects::{VARIABLES_KEY, apply_own_records, apply_scales, apply_variables, put_groups};
mod tables;
mod text;

use document::{
    HandlePolicy, apply_sortents, count_skipped, outside_sections, parse_entities, place_blocks, place_entities, read_blocks, read_objects,
    setup_layouts,
};
#[cfg(test)]
use entities::acad_table;
use entities::{entity, plot_style_names};
use objects::Objects;
use tables::{header, tables};

pub(crate) mod mtext_dxf;

/// Handle maps and references gathered while reading.
#[derive(Default)]
struct Rx {
    /// STYLE record handle (upper case) → text style name.
    styles: HashMap<String, String>,
    /// BLOCK_RECORD handle (upper case) → block name.
    brs: HashMap<String, String>,
    /// LTYPE record handle (upper case) → linetype name (DIMLTYPE, DIMLTEX1, DIMLTEX2).
    ltypes: HashMap<String, String>,
    /// Upper-case block name → (insertion units, explodable) from its BLOCK_RECORD.
    block_props: HashMap<String, (u8, bool, bool)>,
    /// Upper-case names of anonymous `*T` blocks drawn by ACAD_TABLE entities.
    table_blocks: std::collections::HashSet<String>,
    /// Upper-case block names used by INSERTs.
    inserted: std::collections::HashSet<String>,
    /// Tables whose style is known only by TABLESTYLE handle: (table, style handle).
    table_style_fix: Vec<(Handle, String)>,
    /// Multileaders' style handles and block attribute values, resolved with the objects.
    mleader_fix: Vec<(Handle, crate::dxf_mleader::Pending)>,
    /// Upper-case xref block name → the external drawing's path (BLOCK group 1).
    xref_paths: HashMap<String, String>,
    /// Plot style name placeholder handle (upper case) → plot style name (`ACAD_PLOTSTYLENAME`).
    pstyles: HashMap<String, String>,
    /// Upper-case block name → associative array parameters from its BLOCK_RECORD.
    block_arrays: HashMap<String, draftcraft_doc::ArrayParams>,
    /// LAYER record handle (upper case) → layer name (VIEWPORT group 331/341 frozen layers).
    layers: HashMap<String, String>,
    /// UCS record handle (upper case) → UCS name (a layout's named UCS, group 345).
    ucss: HashMap<String, String>,
    /// Annotative entities' (xdictionary handle, AcadAnnotative flag) for resolving context data.
    anno_links: HashMap<Handle, (Option<String>, Option<bool>)>,
    /// Lower-case names of the LTYPE records the file defines.
    named_linetypes: HashSet<String>,
}

impl Rx {
    /// Note an LTYPE record the file defines (as many as the drawing keeps).
    fn name_linetype(&mut self, name: &str) {
        if self.named_linetypes.len() < objects::MAX_OBJECTS {
            self.named_linetypes.insert(name.to_ascii_lowercase());
        }
    }
}

/// Read a DXF file into a drawing.
pub fn read(bytes: &[u8]) -> Result<Drawing> {
    read_budgeted(bytes, 4_000_000)
}

/// A block definition read from BLOCKS: name, base point, description, entities (owner, paper
/// flag, entity) and block flags.
type BlockDef = (String, Vec3, String, Vec<(Option<String>, bool, Entity)>, i64);

/// A layout read from OBJECTS: name, tab order, paper block handle and page setup.
/// A LAYOUT object: name, tab order, block record, page setup and its limits (groups 10/11).
type LayoutDef = (String, u32, String, PageSetup, Option<(Vec2, Vec2)>);

/// Import DXF sections while sharing one materialized-table-cell budget across blocks and entity sections.
fn read_budgeted(bytes: &[u8], table_cells_left: usize) -> Result<Drawing> {
    let tags = draftcraft_dxf::parse(bytes).map_err(|e| IoError::Format(e.to_string()))?;
    read_tags_budgeted(tags, table_cells_left)
}

/// A drawing from the groups of a DXF file another reader made (an R12 DWG file's).
pub(crate) fn read_tags(tags: Vec<Tag>) -> Result<Drawing> {
    read_tags_budgeted(tags, 4_000_000)
}

fn read_tags_budgeted(mut tags: Vec<Tag>, mut table_cells_left: usize) -> Result<Drawing> {
    crate::legacy_names::upgrade(&mut tags);
    let secs = section_slices(&tags);
    if secs.is_empty() {
        return Err(IoError::Format("no sections found".into()));
    }
    let mut d = Drawing::new_imperial();
    d.layouts.clear();
    // A file without $INSUNITS declares no units (#1209); only new drawings take the template's.
    d.header.set_i64("INSUNITS", 0);
    let pstyle_list = plot_style_names(&secs);
    let mut rx = Rx { pstyles: pstyle_list.iter().cloned().collect(), ..Rx::default() };
    let mut blocks: Vec<BlockDef> = Vec::new();
    let mut layout_objs: Vec<LayoutDef> = Vec::new();
    let mut entities = Vec::new();
    // One set for every list: a generated handle must be unique across blocks and ENTITIES
    // (a *MODEL_SPACE block and an ENTITIES record both land in the model space).
    let mut seen_handles = HashSet::new();
    // Model/paper-space handles retain priority if an in-memory drawing or damaged DXF also
    // assigns one to a block entity. This preserves top-level references while letting block
    // handles be repaired before their deferred fixups are recorded.
    let reserved_entity_handles: HashSet<Handle> = secs
        .iter()
        .filter(|s| s.name == "ENTITIES")
        .flat_map(|s| record_slices(s.tags))
        .filter_map(|(_, tags)| common::T(tags).s(5).and_then(|h| Handle::parse_hex(&h)))
        .collect();
    let mut objs = Objects::default();
    // Every handle another program's file already uses is taken before anything gets a new one:
    // its $HANDSEED can be lower than its handles, and entities made while reading (the faces of
    // a polygon mesh) would otherwise get handles that records further on still have. A file
    // DraftCraft wrote names its own next handle, above which its rebuilt records are numbered
    // (#495), so its seed is left to that. Handles in the reserved band above `HANDLE_LIMIT` are
    // reserved for allocation rather than followed (#913): a handle-less entity read before the
    // section that names one is placed would otherwise be given it and replace the record (#1276).
    let ours = secs.iter().any(|s| s.name == "OBJECTS" && s.tags.iter().any(|t| t.code == 3 && t.str_ref() == Some(crate::dxf_ext::HANDSEED_KEY)));
    for s in &secs {
        let entity_section = s.name == "BLOCKS" || s.name == "ENTITIES";
        for t in s.tags.iter().filter(|t| t.code == 5 || t.code == 105) {
            let h = match t.str_ref() {
                Some(s) => Handle::parse_hex(s.trim()),
                None => Handle::parse_hex(t.str().trim()),
            };
            if let Some(h) = h {
                if !ours {
                    d.bump_handseed(h);
                    if entity_section {
                        d.reserve_handle(h);
                    }
                } else if entity_section {
                    // A file DraftCraft wrote numbers its rebuilt records from its own seed
                    // (#495), which must not move; its entity records still keep their handles
                    // from an entity read earlier that has none, until the read ends.
                    d.reserved_handles.insert(h.0);
                }
            }
        }
    }
    let mut skipped = std::collections::BTreeMap::new();
    count_skipped(&mut skipped, "(no section)", outside_sections(&tags));
    for s in &secs {
        match s.name {
            "HEADER" => header(s.tags, &mut d),
            "TABLES" => tables(s.tags, &mut d, &mut rx),
            "BLOCKS" => {
                blocks.extend(read_blocks(s.tags, &mut d, &mut rx, &mut table_cells_left, &mut skipped, &mut seen_handles, &reserved_entity_handles))
            }
            // A damaged file may split its entities over several ENTITIES sections (#865).
            "ENTITIES" => {
                let mut n = 0;
                entities.extend(parse_entities(
                    &record_slices(s.tags),
                    &mut d,
                    &mut rx,
                    &mut n,
                    &mut table_cells_left,
                    &mut HandlePolicy { seen: &mut seen_handles, reserved: &reserved_entity_handles, source_wins: true },
                ));
                count_skipped(&mut skipped, "ENTITIES", n);
            }
            "OBJECTS" => read_objects(s.tags, &mut objs, &mut layout_objs),
            _ => {}
        }
    }
    // A file DraftCraft wrote names its own next handle (#495): its table records and objects
    // are numbered above it and rebuilt on save, so following $HANDSEED would drift every save.
    let own_seed = objs.xrecord_text(crate::dxf_ext::HANDSEED_KEY).and_then(|t| Handle::parse_hex(t.trim()));
    let (paper_block_for, first_layout) = setup_layouts(&mut d, &mut layout_objs, &rx);
    place_blocks(&mut d, blocks, &mut rx, &paper_block_for, &first_layout);
    place_entities(&mut d, entities, &rx, &paper_block_for, &first_layout);
    apply_sortents(&mut d, &objs.sortents, &rx.brs, &paper_block_for, &first_layout);
    objs.apply(&mut d, &rx);
    crate::dxf_image::resolve(&secs, &mut d);
    crate::dxf_underlay::resolve(&secs, &mut d);
    crate::dxf_mline::resolve(&secs, &mut d);
    // Keep handles unique against the header's seed.
    let seed = d.header.str("HANDSEED", "");
    if let Some(h) = own_seed.or_else(|| Handle::parse_hex(&seed)) {
        d.bump_handseed(Handle(h.0.saturating_sub(1)));
    }
    if d.layer("0").is_none() {
        d.layers.insert(0, Layer::default());
    }
    crate::dxf_raw::read(&secs, &mut d);
    crate::dxf_ext::keep_plot_style_names(&mut d, pstyle_list.into_iter().map(|(_, n)| n));
    crate::dxf_clip::read(&mut d);
    #[cfg(feature = "solids")]
    crate::solid_file::recover(&mut d);
    crate::xrecords::lift(&mut d);
    crate::read_finish::finish(&mut d, Some(&rx.named_linetypes));
    // What objects of other applications draw, from their proxy graphics (by table index).
    d.draw_proxies();
    crate::text_marks::record(&mut d);
    d.skipped_records = skipped;
    // Every record is placed now, and an object holding a reserved handle keeps it from new
    // objects by itself. Kept, the set would be copied with every undo step of the drawing.
    d.reserved_handles.clear();
    Ok(d)
}

/// An entity from the groups of a DXF record of type `kind` (without its `0` group), as the
/// reader makes it, with plain strings as [`crate::entity_groups`] gives them (not the file's
/// `^ ` escapes). AutoLISP's `entmake` and `entmod` are built on it.
pub fn entity_from_groups(kind: &str, tags: &[Tag]) -> Option<(Common, EntityKind)> {
    // AutoLISP's strings are plain: escape them as the file has them (see `entity_groups`).
    let mut tags = tags.to_vec();
    mtext_dxf::map_text_groups(kind, &mut tags, mtext_dxf::encode_line);
    entity(&kind.to_ascii_uppercase(), &tags)
}

#[cfg(test)]
mod table_budget_tests {
    use super::*;
    /// Build synthetic table tags with a requested row and column count for allocation-budget checks.
    fn table_tags(rows: i64, cols: i64) -> Vec<Tag> {
        vec![Tag::s(100, "AcDbTable"), Tag::i(91, rows), Tag::i(92, cols), Tag::i(171, 1), Tag::s(1, "cell")]
    }
    /// A table that cannot fit allocates no cell grid, while a smaller table spends only its cell count.
    #[test]
    fn exhausted_budget_rejects_before_materializing_cells() {
        let mut left = 3;
        let table = acad_table(&table_tags(2, 2), &mut left);
        assert!(table.cells.is_empty() && table.row_heights.is_empty() && table.col_widths.is_empty());
        assert_eq!(left, 3);
        let table = acad_table(&table_tags(1, 2), &mut left);
        assert_eq!(table.cells[0].len(), 2);
        assert_eq!(left, 1);
    }
    /// Tables in blocks and repeated entity sections consume one document-wide cell allowance.
    #[test]
    fn blocks_and_entity_sections_share_one_budget() {
        let table = "0\nACAD_TABLE\n100\nAcDbTable\n91\n1\n92\n2\n171\n1\n1\ncell\n";
        let dxf = format!(
            "0\nSECTION\n2\nBLOCKS\n0\nBLOCK\n2\nTEST\n10\n0\n20\n0\n{table}0\nENDBLK\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{table}0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{table}0\nENDSEC\n0\nEOF\n"
        );
        let d = read_budgeted(dxf.as_bytes(), 2).unwrap();
        let block = d.block("TEST").unwrap();
        let count = |e: &Entity| match &e.kind {
            EntityKind::Table(t) => t.cells.iter().map(Vec::len).sum::<usize>(),
            _ => 0,
        };
        assert_eq!(block.entities.iter().map(|e| count(e)).sum::<usize>(), 2);
        assert_eq!(d.model.iter().map(|e| count(e)).sum::<usize>(), 0);
    }
}
