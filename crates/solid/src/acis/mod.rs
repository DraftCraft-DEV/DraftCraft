//! ACIS, the solid modeller data AutoCAD keeps in DWG and DXF files for 3DSOLID, REGION and BODY
//! entities: SAT text up to AutoCAD 2010, SAB binary in the data store from AutoCAD 2013
//! (docs/solids.md, "The ACIS translator").
//!
//! - [`read`] turns ACIS data, in any dialect AutoCAD writes (Spatial's ACIS save formats and
//!   Autodesk's ShapeManager ones, text or binary, scrambled or plain), into kernel bodies.
//! - [`write_sat`] writes a body as SAT save format 400, which every AutoCAD reads from DWG and
//!   DXF 2000 to 2010; [`write_sab`] as SAB save format 700, for the data store of 2013 and later.
//!
//! Both go through STEP, which solidcore reads and writes and which describes a B-rep the same
//! way ACIS does: reading, `cadmpeg-asm` (Apache-2.0) decodes the ACIS records into a neutral
//! B-rep that becomes STEP entities; writing, solidcore's STEP entities become ACIS records.

mod exact;
mod knots;
mod model;
mod pcurve;
mod read;
mod region;
mod retransform;
mod write;

pub use model::scramble;
pub(crate) use read::file_trims;
pub use read::{MAX_DATA, read, read_with_units};
pub use region::{MAX_REGION_LOOPS, read_region};
pub use retransform::{retransform_sab, retransform_sat};

use crate::body::{Body, Result, SolidError};

/// The body as SAT text (save format 400), header and end line included, one record a line.
pub fn write_sat(body: &Body) -> Result<String> {
    Ok(model::sat(&write::body_records(body)?, 1))
}

/// The body as SAB (save format 700): what an AutoCAD 2013 and later data store record holds.
pub fn write_sab(body: &Body) -> Result<Vec<u8>> {
    Ok(model::sab(&write::body_records(body)?, 1))
}

/// Bodies as one SAT text (save format 400): a standalone `.sat` file's content. The header
/// says one unit is a millimetre.
pub fn write_sat_bodies(bodies: &[&Body]) -> Result<String> {
    Ok(model::sat(&joined(bodies)?, bodies.len()))
}

/// Bodies as one SAB stream (save format 700): a standalone `.sab` file's content. The header
/// says one unit is a millimetre.
pub fn write_sab_bodies(bodies: &[&Body]) -> Result<Vec<u8>> {
    Ok(model::sab(&joined(bodies)?, bodies.len()))
}

/// The records of several bodies one after another, each body's references moved past the
/// records before it.
fn joined(bodies: &[&Body]) -> Result<Vec<model::Record>> {
    if bodies.is_empty() {
        return Err(SolidError("there are no solids to write".into()));
    }
    let mut out: Vec<model::Record> = Vec::new();
    for b in bodies {
        let base = out.len();
        let mut records = write::body_records(b)?;
        for r in &mut records {
            for f in &mut r.fields {
                if let model::Field::Ref(Some(i)) = f {
                    *i = i.checked_add(base).ok_or_else(|| SolidError("the solids have too many records".into()))?;
                }
            }
        }
        out.extend(records);
    }
    Ok(out)
}

/// A region (its loops, each its polyline vertices on the XY plane and whether it is an outer
/// loop) as SAT text, save format 400: what a REGION holds in DWG and DXF 2000 to 2010.
pub fn write_region_sat(loops: &[(Vec<draftcraft_geom::PolyVertex>, bool)]) -> Result<String> {
    Ok(model::sat(&region::region_records(loops)?, 1))
}

/// A region as SAB, save format 700: what a REGION's data store record holds from 2013.
pub fn write_region_sab(loops: &[(Vec<draftcraft_geom::PolyVertex>, bool)]) -> Result<Vec<u8>> {
    Ok(model::sab(&region::region_records(loops)?, 1))
}

#[cfg(test)]
mod tests;
