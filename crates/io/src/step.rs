//! STEP files (`.step`, `.stp`): their solids opened as DraftCraft 3D solids, placed where the
//! file's assemblies put them and coloured as the file colours them; and a drawing's 3D solids
//! written as an AP242 file (`draftcraft_solid::step`).
//!
//! A body the file uses many times (a bolt in an assembly) is made once and shared by every
//! solid that places it. Writing finds those shared bodies again and writes each once.

use std::collections::HashMap;
use std::sync::Arc;

use draftcraft_color::{Color, Rgb};
use draftcraft_doc::{Drawing, Entity, EntityKind, Solid3d};
use draftcraft_geom::{Mat4, Vec3};
use draftcraft_solid::Body;
use draftcraft_solid::step::{StepHeader, StepModel, StepSolid, read_step, write_step};

use crate::{IoError, Result};

/// Whether a file name is a STEP file's.
pub fn is_step_name(name: &str) -> bool {
    let ext = std::path::Path::new(name).extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    matches!(ext.as_str(), "step" | "stp")
}

/// Whether bytes are an ISO 10303-21 exchange file (STEP, or IFC, which shares the format).
pub fn looks_like_step(bytes: &[u8]) -> bool {
    let head = bytes.get(..bytes.len().min(64)).unwrap_or_default();
    let text = String::from_utf8_lossy(head);
    text.trim_start_matches('\u{feff}').trim_start().starts_with("ISO-10303-21")
}

/// Millimetres per drawing unit: the drawing's insertion units, else millimetres for a metric
/// drawing and inches for an imperial one.
pub fn mm_per_unit(d: &Drawing) -> f64 {
    match d.header.i64("INSUNITS", 0) {
        1 => 25.4,
        2 => 304.8,
        3 => 1_609_344.0,
        4 => 1.0,
        5 => 10.0,
        6 => 1000.0,
        7 => 1_000_000.0,
        8 => 2.54e-5,
        9 => 0.0254,
        10 => 914.4,
        11 => 1e-7,
        12 => 1e-6,
        13 => 1e-3,
        14 => 100.0,
        15 => 10_000.0,
        16 => 100_000.0,
        17 => 1e12,
        18 => 1.495_978_707e14,
        19 => 9.460_730_472_580_8e18,
        20 => 3.085_677_581_491_367e19,
        // The US survey units: a foot is 1200/3937 m.
        21 => 1_200_000.0 / 3937.0,
        22 => 100_000.0 / 3937.0,
        23 => 3_600_000.0 / 3937.0,
        24 => 6_336_000_000.0 / 3937.0,
        _ if d.header.i64("MEASUREMENT", 0) == 1 => 1.0,
        _ => 25.4,
    }
}

/// A STEP file as a new drawing in millimetres, its solids in model space.
pub fn read(bytes: &[u8]) -> Result<Drawing> {
    let mut d = Drawing::new_metric();
    d.header.set_i64("INSUNITS", 4);
    add_solids(&mut d, bytes, 1.0)?;
    Ok(d)
}

/// A STEP file's solids added to `d`'s model space, scaled into its units (`mm` millimetres per
/// drawing unit). Returns the notes the reading left: what was left out, repaired or approximated.
pub fn add_solids(d: &mut Drawing, bytes: &[u8], mm: f64) -> Result<Vec<String>> {
    if !(mm.is_finite() && mm > 0.0) {
        return Err(IoError::Format("STEP: the drawing's unit has no size".into()));
    }
    let text = String::from_utf8_lossy(bytes);
    if is_ifc(&text) {
        return Err(IoError::Format(
            "this is an IFC file (a building model): DraftCraft reads STEP solid models (AP203, AP214, AP242), not IFC yet".into(),
        ));
    }
    let model = read_step(&text).map_err(|e| IoError::Format(format!("STEP: {}", e.0)))?;
    let mut notes = model.notes.clone();
    let made = place(d, &model, 1.0 / mm, &mut notes);
    if made == 0 {
        return Err(IoError::Format("STEP: none of the file's solids could be placed".into()));
    }
    d.read_notes.extend(notes.iter().map(|n| format!("STEP: {n}")));
    Ok(notes)
}

/// Whether the file's schema is IFC.
fn is_ifc(text: &str) -> bool {
    let head: String = text.chars().take(4096).collect::<String>().to_ascii_uppercase();
    head.find("FILE_SCHEMA")
        .is_some_and(|i| head.get(i..).is_some_and(|rest| rest.get(..rest.find(';').unwrap_or(rest.len())).is_some_and(|s| s.contains("IFC"))))
}

/// Put the model's solids in model space, each body made once (scaled by `s` from millimetres)
/// and shared by every solid that places it. Returns how many solids were placed.
fn place(d: &mut Drawing, model: &StepModel, s: f64, notes: &mut Vec<String>) -> usize {
    let scale = Mat4::scale_about(Vec3::new(0.0, 0.0, 0.0), s);
    let mut made: HashMap<usize, Option<Solid3d>> = HashMap::new();
    let mut count = 0usize;
    for inst in &model.instances {
        let Some(sb) = model.bodies.get(inst.body) else { continue };
        let solid = made
            .entry(inst.body)
            .or_insert_with(|| {
                let r = if (s - 1.0).abs() > 1e-15 {
                    sb.body.transformed(&scale).map_err(|e| e.0).and_then(|b| crate::solid_acis::solid_of(&b))
                } else {
                    crate::solid_acis::solid_of(&sb.body)
                };
                match r {
                    Ok(so) => Some(so),
                    Err(e) => {
                        let name = if sb.name.is_empty() { "a solid".to_string() } else { format!("solid \"{}\"", sb.name) };
                        notes.push(format!("{name} was left out: {e}"));
                        None
                    }
                }
            })
            .clone();
        let Some(mut so) = solid else { continue };
        // Placed in millimetres: the same rotation, its translation in drawing units.
        let mut p = inst.placement;
        for row in p.m.iter_mut().take(3) {
            if let Some(t) = row.get_mut(3) {
                *t *= s;
            }
        }
        so.placement = p;
        let mut e = Entity::new(d.new_handle(), EntityKind::Solid3d(so));
        if let Some([r, g, b]) = sb.colour {
            let c = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
            e.common.color = Color::True(Rgb(c(r), c(g), c(b)));
        }
        d.model.push(e);
        count += 1;
    }
    count
}

/// The drawing's 3D solids (model space, and those in block references placed there) as an
/// AP242 STEP file in millimetres.
pub fn write(d: &Drawing, file_name: &str) -> Result<Vec<u8>> {
    let mut list: Vec<(Arc<Vec<u8>>, Mat4, Option<[f32; 3]>)> = Vec::new();
    collect(d, d.model.iter(), Mat4::IDENTITY, 0, &mut list);
    if list.is_empty() {
        return Err(IoError::Format("STEP: the drawing has no 3D solids to write".into()));
    }
    // One part per distinct stored body and colour: solids sharing one (copies, arrays, an
    // imported assembly) are written once and placed each time; a copy of another colour is a
    // part of its own, as a part has one colour.
    let mut decoded: HashMap<*const Vec<u8>, usize> = HashMap::new();
    let mut bodies: Vec<Body> = Vec::new();
    let mut parts: HashMap<(usize, Option<[u32; 3]>), usize> = HashMap::new();
    let mut placed: Vec<(usize, usize, Mat4, Option<[f32; 3]>)> = Vec::new();
    for (bytes, placement, colour) in &list {
        let ptr = Arc::as_ptr(bytes);
        let i = match decoded.get(&ptr) {
            Some(&i) => i,
            None => {
                let b = Body::decode(bytes).map_err(|e| IoError::Format(format!("STEP: a solid couldn't be read back ({})", e.0)))?;
                bodies.push(b);
                decoded.insert(ptr, bodies.len() - 1);
                bodies.len() - 1
            }
        };
        let n = parts.len();
        let key = *parts.entry((i, colour.map(|c| c.map(f32::to_bits)))).or_insert(n);
        placed.push((i, key, *placement, *colour));
    }
    let solids: Vec<StepSolid<'_>> = placed
        .iter()
        .enumerate()
        .filter_map(|(n, (i, key, placement, colour))| {
            bodies.get(*i).map(|body| StepSolid { name: format!("Solid {}", n + 1), body, placement: *placement, colour: *colour, key: *key })
        })
        .collect();
    let header = StepHeader {
        file_name: std::path::Path::new(file_name).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
        time_stamp: time_stamp(),
        author: String::new(),
        organization: String::new(),
        program: format!("DraftCraft {}", env!("CARGO_PKG_VERSION")),
    };
    write_step(&solids, mm_per_unit(d), &header).map(String::into_bytes).map_err(|e| IoError::Format(format!("STEP: {}", e.0)))
}

/// The drawing's 3D solids (model space, and those in block references placed there): each its
/// stored body and where it sits in the drawing.
pub(crate) fn solids(d: &Drawing) -> Vec<(Arc<Vec<u8>>, Mat4)> {
    let mut list = Vec::new();
    collect(d, d.model.iter(), Mat4::IDENTITY, 0, &mut list);
    list.into_iter().map(|(b, m, _)| (b, m)).collect()
}

/// The time now, as STEP's FILE_NAME writes it (ISO 8601, UTC). Empty in the browser, which has
/// no system clock to read here.
fn time_stamp() -> String {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok().and_then(|d| i64::try_from(d.as_secs()).ok());
        secs.and_then(|s| chrono::DateTime::from_timestamp(s, 0)).map(|t| t.format("%Y-%m-%dT%H:%M:%S").to_string()).unwrap_or_default()
    }
    #[cfg(target_arch = "wasm32")]
    {
        String::new()
    }
}

/// Most block levels followed when collecting solids.
const MAX_DEPTH: usize = 32;
/// Most solids collected.
const MAX_SOLIDS: usize = draftcraft_solid::step::MAX_WRITE_SOLIDS;

/// The solids among `entities`, placed by `at`, and those of the blocks they reference.
fn collect<'a>(
    d: &Drawing,
    entities: impl Iterator<Item = &'a Arc<Entity>>,
    at: Mat4,
    depth: usize,
    out: &mut Vec<(Arc<Vec<u8>>, Mat4, Option<[f32; 3]>)>,
) {
    if depth > MAX_DEPTH {
        return;
    }
    for e in entities {
        if out.len() >= MAX_SOLIDS {
            return;
        }
        match &e.kind {
            EntityKind::Solid3d(so) => {
                let colour = match e.common.color {
                    Color::True(Rgb(r, g, b)) => Some([f32::from(r) / 255.0, f32::from(g) / 255.0, f32::from(b) / 255.0]),
                    _ => None,
                };
                out.push((so.body.clone(), at.mul(&so.placement), colour));
            }
            EntityKind::Insert(ins) => {
                let Some(b) = d.blocks.get(&ins.block) else { continue };
                let rot = Mat4::rotation_about(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 1.0), ins.rotation).unwrap_or(Mat4::IDENTITY);
                let scale =
                    Mat4 { m: [[ins.scale.x, 0.0, 0.0, 0.0], [0.0, ins.scale.y, 0.0, 0.0], [0.0, 0.0, ins.scale.z, 0.0], [0.0, 0.0, 0.0, 1.0]] };
                let base = Mat4::translation(Vec3::new(-b.base.x, -b.base.y, -b.base.z));
                let m = at.mul(&Mat4::translation(ins.insert)).mul(&rot).mul(&scale).mul(&base);
                let cols = ins.cols.clamp(1, 10_000);
                let rows = ins.rows.clamp(1, 10_000);
                for r in 0..rows {
                    for c in 0..cols {
                        let off = rot.apply_vec(Vec3::new(f64::from(c) * ins.col_spacing, f64::from(r) * ins.row_spacing, 0.0));
                        collect(d, b.entities.iter(), Mat4::translation(off).mul(&m), depth + 1, out);
                        if out.len() >= MAX_SOLIDS {
                            return;
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cube_drawing(insunits: i64) -> Drawing {
        let mut d = Drawing::new_metric();
        d.header.set_i64("INSUNITS", insunits);
        let b = draftcraft_solid::box_solid(Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 2.0, 3.0)).unwrap();
        let so = crate::solid_acis::solid_of(&b).unwrap();
        let shared = so.body.clone();
        for k in 0..3 {
            let mut s2 = Solid3d { body: shared.clone(), ..so.clone() };
            s2.placement = Mat4::translation(Vec3::new(f64::from(k) * 10.0, 0.0, 0.0));
            let mut e = Entity::new(d.new_handle(), EntityKind::Solid3d(s2));
            if k == 1 {
                e.common.color = Color::True(Rgb(255, 0, 0));
            }
            d.model.push(e);
        }
        d
    }

    fn solids(d: &Drawing) -> Vec<&Solid3d> {
        d.model.iter().filter_map(|e| if let EntityKind::Solid3d(s) = &e.kind { Some(s) } else { None }).collect()
    }

    /// Every insertion unit AutoCAD has, US survey feet among them, has its size; only an
    /// unknown one falls back to the drawing's measurement system.
    #[test]
    fn every_insertion_unit_has_its_size() {
        let mm = |u: i64| {
            let mut d = Drawing::new_metric();
            d.header.set_i64("INSUNITS", u);
            mm_per_unit(&d)
        };
        assert!((mm(21) - 304.800_609_6).abs() < 1e-6, "{}", mm(21));
        assert!((mm(15) - 10_000.0).abs() < 1e-9);
        for u in 1..=24 {
            assert!(mm(u).is_finite() && mm(u) > 0.0, "{u}");
        }
        assert!(mm(4) != mm(21) && mm(2) != mm(21));
    }

    #[test]
    fn a_drawing_round_trips_through_step() {
        let d = cube_drawing(4);
        let bytes = write(&d, "cubes.step").unwrap();
        let text = String::from_utf8(bytes.clone()).unwrap();
        // The shared body: once for the two plain copies, once for the red one (a part has one colour).
        assert_eq!(text.matches("MANIFOLD_SOLID_BREP").count(), 2, "{}", text.matches("MANIFOLD_SOLID_BREP").count());
        assert!(looks_like_step(&bytes));
        let back = read(&bytes).unwrap();
        let s = solids(&back);
        assert_eq!(s.len(), 3);
        assert!(s.iter().all(|x| (x.volume - 6.0).abs() < 1e-9), "{:?}", s.iter().map(|x| x.volume).collect::<Vec<_>>());
        let shared = (0..s.len()).filter(|&i| (0..s.len()).any(|j| i != j && Arc::ptr_eq(&s[i].body, &s[j].body))).count();
        assert_eq!(shared, 2, "the two plain copies share one body");
        let mut xs: Vec<f64> = s.iter().map(|x| x.placement.m[0][3]).collect();
        xs.sort_by(f64::total_cmp);
        assert_eq!(xs, vec![0.0, 10.0, 20.0]);
        assert_eq!(back.model.iter().filter(|e| matches!(e.common.color, Color::True(Rgb(255, 0, 0)))).count(), 1);
    }

    #[test]
    fn units_convert_both_ways() {
        // An inch drawing written: 25.4 mm per unit in the file; read into an inch drawing again.
        let d = cube_drawing(1);
        let bytes = write(&d, "cubes.step").unwrap();
        let mm = read(&bytes).unwrap();
        assert!(solids(&mm).iter().all(|x| (x.volume - 6.0 * 25.4f64.powi(3)).abs() < 1e-6 * 6.0 * 25.4f64.powi(3)));
        let mut inch = Drawing::new_imperial();
        inch.header.set_i64("INSUNITS", 1);
        add_solids(&mut inch, &bytes, 25.4).unwrap();
        let s = solids(&inch);
        assert_eq!(s.len(), 3);
        assert!(s.iter().all(|x| (x.volume - 6.0).abs() < 1e-6), "{:?}", s.iter().map(|x| x.volume).collect::<Vec<_>>());
        let mut xs: Vec<f64> = s.iter().map(|x| x.placement.m[0][3]).collect();
        xs.sort_by(f64::total_cmp);
        assert!((xs[2] - 20.0).abs() < 1e-9, "{xs:?}");
    }

    #[test]
    fn ifc_and_empty_drawings_are_refused_with_a_reason() {
        let ifc = b"ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('a.ifc','',(''),(''),'','','');\nFILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;\nENDSEC;\nEND-ISO-10303-21;\n";
        let e = read(ifc).err().map(|e| e.to_string()).unwrap_or_default();
        assert!(e.contains("IFC"), "{e}");
        assert!(write(&Drawing::new_metric(), "x.step").is_err());
        assert!(read(b"").is_err());
        assert!(is_step_name("a/B.STP") && is_step_name("x.step") && !is_step_name("x.dxf"));
    }

    #[test]
    fn solids_in_block_references_are_written_where_they_are() {
        use draftcraft_doc::{Block, Insert};
        let mut d = Drawing::new_metric();
        let b = draftcraft_solid::box_solid(Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 1.0, 1.0)).unwrap();
        let so = crate::solid_acis::solid_of(&b).unwrap();
        let mut blk = Block::new("CUBE");
        let h = d.new_handle();
        blk.entities.push(Entity::new(h, EntityKind::Solid3d(so)));
        d.blocks.insert("CUBE".into(), Arc::new(blk));
        let ins = Insert {
            block: "CUBE".into(),
            insert: Vec3::new(5.0, 0.0, 0.0),
            scale: Vec3::new(1.0, 1.0, 1.0),
            rotation: 0.0,
            attribs: Vec::new(),
            cols: 2,
            rows: 1,
            col_spacing: 10.0,
            row_spacing: 0.0,
            clip: None,
        };
        let h = d.new_handle();
        d.model.push(Entity::new(h, EntityKind::Insert(ins)));
        let back = read(&write(&d, "blocks.step").unwrap()).unwrap();
        let mut xs: Vec<f64> = solids(&back).iter().map(|x| x.placement.m[0][3]).collect();
        xs.sort_by(f64::total_cmp);
        assert_eq!(xs, vec![5.0, 15.0]);
    }
}
