//! ACIS files (`.sat` text, `.sab` binary): their bodies opened as DraftCraft 3D solids
//! (ACISIN, IMPORT, OPEN), and a drawing's 3D solids written as one (ACISOUT, EXPORT)
//! through `draftcraft_solid::acis`, the translator DWG and DXF files use for 3DSOLID data.
//!
//! A file's lengths are in its own units, which its header gives in millimetres; a drawing read
//! from one is in millimetres. A file written holds the solids in millimetres, as the header says.

use std::sync::Arc;

use draftcraft_doc::{Drawing, Entity, EntityKind};
use draftcraft_geom::{Mat4, Vec3};
use draftcraft_solid::Body;
use draftcraft_solid::acis;

use crate::step::mm_per_unit;
use crate::{IoError, Result};

/// Whether a file name is an ACIS file's: `.sat` (text) or `.sab` (binary).
pub fn is_acis_name(name: &str) -> bool {
    matches!(ext(name).as_str(), "sat" | "sab")
}

/// Whether a file name asks for binary ACIS (`.sab`).
pub fn is_sab_name(name: &str) -> bool {
    ext(name) == "sab"
}

fn ext(name: &str) -> String {
    std::path::Path::new(name).extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default()
}

/// Whether bytes start as binary ACIS does (Spatial's `ACIS BinaryFile`, ShapeManager's
/// `ASM BinaryFile`).
pub fn looks_like_sab(bytes: &[u8]) -> bool {
    bytes.starts_with(b"ACIS BinaryFile") || bytes.starts_with(b"ASM BinaryFile")
}

/// An ACIS file as a new drawing in millimetres, its bodies 3D solids in model space.
pub fn read(bytes: &[u8]) -> Result<Drawing> {
    let mut d = Drawing::new_metric();
    d.header.set_i64("INSUNITS", 4);
    add_solids(&mut d, bytes, 1.0)?;
    Ok(d)
}

/// An ACIS file's bodies added to `d`'s model space as 3D solids, scaled into its units (`mm`
/// millimetres per drawing unit). Returns how many were added.
pub fn add_solids(d: &mut Drawing, bytes: &[u8], mm: f64) -> Result<usize> {
    if !(mm.is_finite() && mm > 0.0) {
        return Err(IoError::Format("ACIS: the drawing's unit has no size".into()));
    }
    let (bodies, file_mm) = acis::read_with_units(bytes).map_err(|e| IoError::Format(format!("ACIS: {}", e.0)))?;
    let k = file_mm / mm;
    if !(k.is_finite() && k > 0.0) {
        return Err(IoError::Format("ACIS: the file's unit has no size".into()));
    }
    let scale = Mat4::scale_about(Vec3::new(0.0, 0.0, 0.0), k);
    let mut made = 0usize;
    let mut notes = Vec::new();
    for (i, b) in bodies.into_iter().enumerate() {
        let r = if (k - 1.0).abs() > 1e-15 { b.transformed(&scale).map_err(|e| e.0) } else { Ok(b) };
        match r.and_then(|b| crate::solid_acis::solid_of(&b)) {
            Ok(so) => {
                let e = Entity::new(d.new_handle(), EntityKind::Solid3d(so));
                d.model.push(e);
                made += 1;
            }
            Err(e) => notes.push(format!("ACIS: body {} was left out: {e}", i + 1)),
        }
    }
    d.read_notes.extend(notes);
    if made == 0 {
        return Err(IoError::Format("ACIS: none of the file's bodies could be made into solids".into()));
    }
    Ok(made)
}

/// The drawing's 3D solids (model space, and those in block references placed there) as an
/// ACIS file in millimetres: SAB (save format 700) when `sab`, else SAT text (save format 400).
pub fn write(d: &Drawing, sab: bool) -> Result<Vec<u8>> {
    let list = crate::step::solids(d);
    if list.is_empty() {
        return Err(IoError::Format("ACIS: the drawing has no 3D solids to write".into()));
    }
    write_solids(&list, mm_per_unit(d), sab)
}

/// Solids (each its stored body and where it sits, in drawing units of `mm` millimetres) as an
/// ACIS file in millimetres.
pub fn write_solids(list: &[(Arc<Vec<u8>>, Mat4)], mm: f64, sab: bool) -> Result<Vec<u8>> {
    let to_mm = Mat4::scale_about(Vec3::new(0.0, 0.0, 0.0), mm);
    let mut bodies: Vec<Body> = Vec::with_capacity(list.len());
    for (bytes, placement) in list {
        let b = Body::decode(bytes).map_err(|e| IoError::Format(format!("ACIS: a solid couldn't be read back ({})", e.0)))?;
        let b = b.transformed(&to_mm.mul(placement)).map_err(|e| IoError::Format(format!("ACIS: a solid couldn't be placed ({})", e.0)))?;
        bodies.push(b);
    }
    let refs: Vec<&Body> = bodies.iter().collect();
    if sab {
        acis::write_sab_bodies(&refs).map_err(|e| IoError::Format(format!("ACIS: {}", e.0)))
    } else {
        acis::write_sat_bodies(&refs).map(String::into_bytes).map_err(|e| IoError::Format(format!("ACIS: {}", e.0)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use draftcraft_doc::Solid3d;

    /// A box 1 × 2 × 3 drawing units, placed twice (one shared body), in a drawing of `insunits`.
    fn boxes(insunits: i64) -> Drawing {
        let mut d = Drawing::new_metric();
        d.header.set_i64("INSUNITS", insunits);
        let b = draftcraft_solid::box_solid(Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 2.0, 3.0)).unwrap();
        let so = crate::solid_acis::solid_of(&b).unwrap();
        for k in 0..2 {
            let s2 = Solid3d { placement: Mat4::translation(Vec3::new(f64::from(k) * 10.0, 0.0, 0.0)), ..so.clone() };
            let e = Entity::new(d.new_handle(), EntityKind::Solid3d(s2));
            d.model.push(e);
        }
        d
    }

    fn solids(d: &Drawing) -> Vec<&Solid3d> {
        d.model.iter().filter_map(|e| if let EntityKind::Solid3d(s) = &e.kind { Some(s) } else { None }).collect()
    }

    /// Where a solid's body sits: the middle of its corners, in the drawing.
    fn middle(s: &Solid3d) -> Vec3 {
        let n = s.look.positions.len().max(1) as f64;
        s.look.positions.iter().fold(Vec3::new(0.0, 0.0, 0.0), |a, p| a + s.world(*p)) * (1.0 / n)
    }

    #[test]
    fn a_drawings_solids_round_trip_through_sat_and_sab() {
        let d = boxes(4);
        for (name, sab) in [("parts.sat", false), ("parts.sab", true)] {
            let bytes = crate::write(&d, name).unwrap();
            assert_eq!(looks_like_sab(&bytes), sab, "{name}");
            let back = crate::read(&bytes, name).unwrap();
            let got = solids(&back);
            assert_eq!(got.len(), 2, "{name}");
            for s in &got {
                assert!((s.volume - 6.0).abs() < 1e-6, "{name}: volume {}", s.volume);
            }
            // Each where it was: one at the origin, one 10 along X.
            let mut xs: Vec<f64> = got.iter().map(|s| middle(s).x).collect();
            xs.sort_by(f64::total_cmp);
            assert!((xs[0] - 0.5).abs() < 1e-6 && (xs[1] - 10.5).abs() < 1e-6, "{name}: {xs:?}");
        }
    }

    #[test]
    /// The file is in millimetres: a drawing in inches writes its solids 25.4 times bigger, and
    /// a drawing in inches reads them back at their size.
    fn an_acis_file_is_in_millimetres() {
        let inch = boxes(1);
        let bytes = crate::write(&inch, "parts.sab").unwrap();
        let mm = read(&bytes).unwrap();
        let v = solids(&mm)[0].volume;
        assert!((v - 6.0 * 25.4f64.powi(3)).abs() < 1e-3 * v, "{v}");
        let mut back = Drawing::new_metric();
        back.header.set_i64("INSUNITS", 1);
        assert_eq!(add_solids(&mut back, &bytes, 25.4).unwrap(), 2);
        assert!((solids(&back)[0].volume - 6.0).abs() < 1e-6);
    }

    #[test]
    fn names_and_bad_files() {
        assert!(is_acis_name("A.SAT") && is_acis_name("b.sab") && !is_acis_name("c.step"));
        assert!(is_sab_name("x.SAB") && !is_sab_name("x.sat"));
        assert!(write(&Drawing::new_metric(), false).is_err(), "no solids to write");
        for junk in [&b""[..], b"400 0 1 0\n", b"ACIS BinaryFile\x00\x01", b"not acis at all"] {
            assert!(read(junk).is_err(), "{junk:?}");
        }
    }
}
