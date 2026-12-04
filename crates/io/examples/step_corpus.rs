//! Opens every STEP file (`.step`, `.stp`) under a folder, writes the drawing back as STEP, opens
//! that again, and prints one JSON line per file: the solids and their volume each time, the read
//! notes, and how long it took. With `--features solids` (without it STEP is not read).
//!
//! `cargo run --release -p draftcraft-io --features solids --example step_corpus -- DIR [I/N] > out.jsonl`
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

fn solids(d: &draftcraft_doc::Drawing) -> (usize, f64) {
    let v: Vec<f64> = d
        .model
        .iter()
        .filter_map(|e| match &e.kind {
            draftcraft_doc::EntityKind::Solid3d(s) => {
                let m = &s.placement.m;
                let g = |r: usize, c: usize| m.get(r).and_then(|row| row.get(c)).copied().unwrap_or(0.0);
                let det = g(0, 0) * (g(1, 1) * g(2, 2) - g(1, 2) * g(2, 1)) - g(0, 1) * (g(1, 0) * g(2, 2) - g(1, 2) * g(2, 0))
                    + g(0, 2) * (g(1, 0) * g(2, 1) - g(1, 1) * g(2, 0));
                Some(s.volume * det.abs())
            }
            _ => None,
        })
        .collect();
    (v.len(), v.iter().sum())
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
        let ext = p.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        if ext != "step" && ext != "stp" {
            continue;
        }
        let Ok(bytes) = std::fs::read(&p) else { continue };
        let rel = p.strip_prefix(&dir).unwrap_or(&p).to_string_lossy().to_string();
        let mut row = serde_json::json!({ "file": rel, "bytes": bytes.len() });
        let t = std::time::Instant::now();
        match std::panic::catch_unwind(|| draftcraft_io::read(&bytes, "in.step")) {
            Err(_) => row["open"] = "PANIC".into(),
            Ok(Err(e)) => row["open"] = serde_json::json!(format!("error: {e}")),
            Ok(Ok(d)) => {
                let (n, v) = solids(&d);
                row["open"] = "ok".into();
                row["solids"] = n.into();
                row["volume"] = v.into();
                row["notes"] = d.read_notes.len().into();
                row["note_sample"] = d.read_notes.iter().take(3).cloned().collect::<Vec<_>>().into();
                row["open_ms"] = (t.elapsed().as_millis() as u64).into();
                let t = std::time::Instant::now();
                match std::panic::catch_unwind(|| draftcraft_io::write(&d, "out.step")) {
                    Err(_) => row["write"] = "PANIC".into(),
                    Ok(Err(e)) => row["write"] = serde_json::json!(format!("error: {e}")),
                    Ok(Ok(out)) => {
                        row["write"] = "ok".into();
                        match std::panic::catch_unwind(|| draftcraft_io::read(&out, "back.step")) {
                            Err(_) => row["reread"] = "PANIC".into(),
                            Ok(Err(e)) => row["reread"] = serde_json::json!(format!("error: {e}")),
                            Ok(Ok(back)) => {
                                let (n2, v2) = solids(&back);
                                row["reread"] = "ok".into();
                                row["solids_back"] = n2.into();
                                row["volume_back"] = v2.into();
                            }
                        }
                    }
                }
                row["write_ms"] = (t.elapsed().as_millis() as u64).into();
            }
        }
        println!("{row}");
    }
}
