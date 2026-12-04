//! Opens every DSTV NC file (`.nc1`, and `.nc` files that start with an `ST` block) under a folder
//! and prints one JSON line per file: whether it read, what member it is, whether the 3D solid
//! was built, its volume against the faces' own, and the read notes. Other files are skipped.
//!
//! `cargo run --release -p draftcraft-io --features solids --example nc1_corpus -- DIR [I/N] > out.jsonl`
//!
//! With `I/N` (say `0/3`), only every N-th file from the I-th: run N at once to use N cores.
//!
//! The folder's files are read only; nothing is written next to them.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};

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
                let solids: Vec<f64> = d
                    .model
                    .iter()
                    .filter_map(|e| match &e.kind {
                        draftcraft_doc::EntityKind::Solid3d(s) => Some(s.volume),
                        _ => None,
                    })
                    .collect();
                row["open"] = "ok".into();
                row["solids"] = solids.len().into();
                row["solid_volume"] = solids.iter().sum::<f64>().into();
                row["entities"] = d.model.iter().count().into();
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
