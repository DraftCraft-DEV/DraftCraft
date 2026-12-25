//! solidcore body files (`.smb`): one solid body in the 3D kernel's own exact form, opened as a
//! DraftCraft 3D solid (SMBIN, IMPORT, OPEN) and written from one (SMBOUT, EXPORT).
//!
//! It is the form a drawing keeps its solids in (`draftcraft_solid::Body::encode`), so nothing is
//! translated or approximated. The file says nothing about units: its lengths are millimetres, as
//! solidcore and SolidCraft use them. It holds one body, no name, colour or layer.

use draftcraft_doc::{Drawing, Entity, EntityKind};
use draftcraft_geom::{Mat4, Vec3};
use draftcraft_solid::Body;

use crate::step::mm_per_unit;
use crate::{IoError, Result};

/// Whether a file name is a solidcore body file's (`.smb`).
pub fn is_smb_name(name: &str) -> bool {
    std::path::Path::new(name).extension().is_some_and(|e| e.eq_ignore_ascii_case("smb"))
}

fn bad(msg: impl std::fmt::Display) -> IoError {
    IoError::Format(format!("SMB: {msg}"))
}

/// A `.smb` file as a new drawing in millimetres, its body a 3D solid in model space.
pub fn read(bytes: &[u8]) -> Result<Drawing> {
    let body = Body::from_smb(bytes).map_err(|e| bad(e.0))?;
    if body.solid_count().map_err(|e| bad(e.0))? == 0 {
        return Err(bad("the file's body encloses no volume, so it is not a solid"));
    }
    let so = crate::solid_acis::solid_of(&body).map_err(bad)?;
    let mut d = Drawing::new_metric();
    d.header.set_i64("INSUNITS", 4);
    let e = Entity::new(d.new_handle(), EntityKind::Solid3d(so));
    d.model.push(e);
    Ok(d)
}

/// The drawing's one 3D solid (in model space, or in a block reference placed there) as a `.smb`
/// file in millimetres. A file holds one body: a drawing with several solids is refused.
pub fn write(d: &Drawing) -> Result<Vec<u8>> {
    let list = crate::step::solids(d);
    let (bytes, placement) = match list.as_slice() {
        [one] => one,
        [] => return Err(bad("the drawing has no 3D solids to write")),
        many => return Err(bad(format!("a file holds one solid and the drawing has {}: SMBOUT writes a file for each", many.len()))),
    };
    let body = Body::decode(bytes).map_err(|e| bad(format!("the solid couldn't be read back ({})", e.0)))?;
    let place = Mat4::scale_about(Vec3::new(0.0, 0.0, 0.0), mm_per_unit(d)).mul(placement);
    // A solid that is already where it belongs keeps its exact bytes.
    let body =
        if place == Mat4::IDENTITY { body } else { body.transformed(&place).map_err(|e| bad(format!("the solid couldn't be placed ({})", e.0)))? };
    body.to_smb().map_err(|e| bad(e.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use draftcraft_doc::Solid3d;

    /// A box 10 × 20 × 5 drawing units at `at`, in a drawing of `insunits`.
    fn boxes(insunits: i64, at: &[f64]) -> Drawing {
        let mut d = Drawing::new_metric();
        d.header.set_i64("INSUNITS", insunits);
        let b = draftcraft_solid::box_solid(Vec3::new(0.0, 0.0, 0.0), Vec3::new(10.0, 20.0, 5.0)).unwrap();
        let so = crate::solid_acis::solid_of(&b).unwrap();
        for x in at {
            let s = Solid3d { placement: Mat4::translation(Vec3::new(*x, 0.0, 0.0)), ..so.clone() };
            let e = Entity::new(d.new_handle(), EntityKind::Solid3d(s));
            d.model.push(e);
        }
        d
    }

    fn only(d: &Drawing) -> &Solid3d {
        let all: Vec<_> = d.model.iter().filter_map(|e| if let EntityKind::Solid3d(s) = &e.kind { Some(s) } else { None }).collect();
        assert_eq!(all.len(), 1);
        all[0]
    }

    #[test]
    fn a_solid_comes_back_exactly_and_writes_the_same_bytes() {
        let bytes = crate::write(&boxes(4, &[0.0]), "part.smb").unwrap();
        let d = crate::read(&bytes, "PART.SMB").unwrap();
        assert_eq!(d.header.i64("INSUNITS", 0), 4, "a drawing in millimetres");
        let s = only(&d);
        assert_eq!((s.faces, s.edges), (6, 12));
        assert!((s.volume - 1000.0).abs() < 1e-9, "{}", s.volume);
        assert_eq!(crate::write(&d, "part.smb").unwrap(), bytes);
    }

    #[test]
    fn the_file_is_in_millimetres_whatever_the_drawings_unit() {
        // (INSUNITS, millimetres per unit): inches, feet, metres.
        for (unit, mm) in [(1, 25.4f64), (2, 304.8), (6, 1000.0)] {
            let d = crate::read(&crate::write(&boxes(unit, &[3.0]), "part.smb").unwrap(), "part.smb").unwrap();
            let (s, want) = (only(&d), 1000.0 * mm.powi(3));
            assert!((s.volume / want - 1.0).abs() < 1e-9, "INSUNITS {unit}: {} for {want}", s.volume);
            let low = s.look.positions.iter().map(|p| s.world(*p).x).fold(f64::INFINITY, f64::min);
            assert!((low - 3.0 * mm).abs() < 1e-6 * mm, "INSUNITS {unit}: it stays where it was placed ({low})");
        }
    }

    #[test]
    fn a_file_holds_one_solid() {
        let none = crate::write(&boxes(4, &[]), "part.smb").unwrap_err().to_string();
        assert!(none.contains("no 3D solids"), "{none}");
        let two = crate::write(&boxes(4, &[0.0, 50.0]), "part.smb").unwrap_err().to_string();
        assert!(two.contains("has 2") && two.contains("SMBOUT"), "{two}");
    }

    #[test]
    fn a_file_that_is_no_body_is_an_error_never_a_panic() {
        let good = crate::write(&boxes(4, &[0.0]), "part.smb").unwrap();
        assert!(read(b"").is_err());
        assert!(read(b"not a body at all").is_err());
        // Cut short anywhere, and with bytes changed along its length.
        for i in 0..40 {
            let at = good.len() * i / 40;
            assert!(read(&good[..at]).is_err(), "cut at {at} of {}", good.len());
            let mut spoiled = good.clone();
            for b in spoiled.iter_mut().skip(at).take(8) {
                *b = 0xFF;
            }
            let _ = read(&spoiled);
        }
        assert!(is_smb_name("a/B.SMB") && !is_smb_name("b.sab") && !is_smb_name("smb"));
    }
}
