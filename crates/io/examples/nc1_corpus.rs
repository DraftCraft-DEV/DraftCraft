//! Opens every DSTV NC file (`.nc1`, and `.nc` files that start with an `ST` block) under a folder
//! and prints one JSON line per file: whether it read, what member it is, whether the 3D solid
//! was built, its volume against the faces' own, and the read notes; whether the part is written back
//! as the same bytes, also after a save as DXF and as DWG; and for a plate, whether the file written
//! from its geometry alone is the same plate. Other files are skipped.
//!
//! `cargo run --release -p draftcraft-io --features solids --example nc1_corpus -- DIR [I/N] > out.jsonl`
//!
//! With `I/N` (say `0/3`), only every N-th file from the I-th: run N at once to use N cores.
//!
//! The folder's files are read only; nothing is written next to them.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};

use draftcraft_doc::Drawing;
use draftcraft_doc::parts::{self, Found};
use draftcraft_dstv::Plate;

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(&p, out);
        } else {
            out.push(p);
        }
    }
}

/// Whether `d` saved as NC1 is `bytes` again.
fn written_back(d: &Drawing, bytes: &[u8]) -> String {
    match draftcraft_io::write(d, "part.nc1") {
        Err(e) => format!("error: {e}"),
        Ok(b) if b == bytes => "same".into(),
        Ok(_) => "differs".into(),
    }
}

/// The same after `d` was saved in another format and opened again.
fn through(d: &Drawing, name: &str, bytes: &[u8]) -> String {
    match draftcraft_io::write(d, name).and_then(|b| draftcraft_io::read(&b, name)) {
        Err(e) => format!("error: {e}"),
        Ok(d) => written_back(&d, bytes),
    }
}

/// A plate written from its geometry, against the file it came from.
fn redrawn(d: &Drawing, bytes: &[u8]) -> String {
    let mut d = d.clone();
    for b in d.blocks.values_mut() {
        if let Some(Found::Read(mut k)) = parts::nc1_of(b) {
            k.changed = true;
            parts::set_nc1(std::sync::Arc::make_mut(b), &k);
        }
    }
    let plate = |b: &[u8]| -> Result<Plate, String> {
        let part = draftcraft_dstv::read_nc1_bytes(b).map_err(|e| e.to_string())?;
        Plate::new(&part, None)
    };
    match draftcraft_io::write(&d, "part.nc1").map_err(|e| e.to_string()).and_then(|b| Ok((plate(&b)?, plate(bytes)?))) {
        Err(e) => format!("error: {e}"),
        Ok((now, was)) => {
            let count = |p: &Plate| (p.holes.len(), p.cutouts.len(), p.slots.len());
            let area = (now.area() / was.area() - 1.0).abs();
            match (area < 1e-4 && (now.thickness - was.thickness).abs() < 1e-6, count(&now) == count(&was)) {
                (true, true) => "same".into(),
                (true, false) => format!("same area, {:?} for {:?} holes, cut-outs and slots", count(&now), count(&was)),
                (false, _) => format!("area differs by {area:.2e}, {:?} for {:?}", count(&now), count(&was)),
            }
        }
    }
}

fn main() {
    let dir = std::env::args().nth(1).expect("a folder");
    let mut files = Vec::new();
    walk(Path::new(&dir), &mut files);
    files.sort();
    let (i, n) = std::env::args()
        .nth(2)
        .and_then(|s| {
            let (i, n) = s.split_once('/')?;
            Some((i.parse::<usize>().ok()?, n.parse::<usize>().ok()?.max(1)))
        })
        .unwrap_or((0, 1));
    for p in files.into_iter().skip(i).step_by(n) {
        let Ok(bytes) = std::fs::read(&p) else { continue };
        let name = p.to_string_lossy().to_string();
        if !draftcraft_io::nc1::is_nc1(&name, &bytes) {
            continue;
        }
        let rel = p.strip_prefix(&dir).unwrap_or(&p).to_string_lossy().to_string();
        let started = std::time::Instant::now();
        let mut row = serde_json::json!({ "file": rel });
        match draftcraft_dstv::read_nc1_bytes(&bytes) {
            Err(e) => row["read"] = serde_json::json!(format!("refused: {e}")),
            Ok(part) => {
                row["read"] = "ok".into();
                row["code"] = part.header.code.trim().into();
                row["profile"] = part.header.profile.trim().into();
                row["holes"] = part.holes.len().into();
                match draftcraft_dstv::member(&part, None, None) {
                    Err(e) => row["member"] = serde_json::json!(format!("refused: {e}")),
                    Ok(m) => {
                        row["member"] = m.section.name().into();
                        row["faces"] = m.faces.len().into();
                        row["face_volume"] = m.volume_hint().into();
                        row["losses"] = m.losses.iter().map(|l| format!("{}:{}", l.code, l.subject)).collect::<Vec<_>>().into();
                    }
                }
            }
        }
        // The whole open, as DraftCraft does it.
        let opened = std::panic::catch_unwind(|| draftcraft_io::read(&bytes, &name));
        match opened {
            Err(_) => row["open"] = "PANIC".into(),
            Ok(Err(e)) => row["open"] = serde_json::json!(format!("error: {e}")),
            Ok(Ok(d)) => {
                // The part is a block: its objects are there.
                let objects = || d.model.iter().chain(d.blocks.values().flat_map(|b| b.entities.iter()));
                let solids: Vec<f64> = objects()
                    .filter_map(|e| match &e.kind {
                        draftcraft_doc::EntityKind::Solid3d(s) => Some(s.volume),
                        _ => None,
                    })
                    .collect();
                row["open"] = "ok".into();
                row["solids"] = solids.len().into();
                row["solid_volume"] = solids.iter().sum::<f64>().into();
                row["entities"] = objects().count().into();
                row["written"] = written_back(&d, &bytes).into();
                row["through_dxf"] = through(&d, "part.dxf", &bytes).into();
                row["through_dwg"] = through(&d, "part.dwg", &bytes).into();
                if row["member"] == draftcraft_dstv::Section::Plate.name() {
                    row["redrawn"] = redrawn(&d, &bytes).into();
                }
                row["flat"] = d.read_notes.iter().any(|n| n.contains("drawn flat")).into();
                if let Some(n) = d.read_notes.iter().find(|n| n.contains("couldn't be built")) {
                    row["solid_error"] = n.clone().into();
                }
            }
        }
        row["ms"] = (started.elapsed().as_millis() as u64).into();
        println!("{row}");
    }
}
