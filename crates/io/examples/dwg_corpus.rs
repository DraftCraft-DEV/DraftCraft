//! A survey of a folder of drawings, for mapping DWG and DXF support against real files: one JSON
//! line per file with its format and version, the program that saved it, the types it holds (DWG:
//! every object of the file by type, and its classes; DXF: the census), whether DraftCraft opens
//! it and what the read notes say, its 3D content, the modeler header of every 3D solid, region
//! and body (ACIS SAT or SAB), and, where a DWG and a DXF of the same name sit side by side, the
//! differences between the two readings.
//!
//! `cargo run -p draftcraft-io --example dwg_corpus -- DIR [I/N] > out.jsonl`
//!
//! With `I/N` (say `0/3`), only every N-th file from the I-th: run N at once to use N cores.
//! The folder's files are read only; nothing is written next to them. Each reading runs under
//! `catch_unwind`, so a panic is a finding, not the end of the survey.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::panic::AssertUnwindSafe;
use std::path::{Path, PathBuf};

use draftcraft_doc::{Drawing, EntityKind};
use serde_json::{Value, json};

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

fn ext(p: &Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default()
}

/// The printable UTF-16LE runs of a section (the application information of 2004-and-later files
/// is UTF-16 text from 2007, 8-bit before).
fn strings(b: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for pair in b.chunks_exact(2) {
        let c = u16::from_le_bytes([pair[0], pair[1]]);
        match char::from_u32(u32::from(c)) {
            Some(ch) if (' '..='~').contains(&ch) => cur.push(ch),
            _ => {
                if cur.len() >= 3 {
                    out.push(std::mem::take(&mut cur));
                }
                cur.clear();
            }
        }
    }
    if cur.len() >= 3 {
        out.push(cur);
    }
    if out.is_empty() {
        let mut cur = String::new();
        for &c in b {
            if (b' '..=b'~').contains(&c) {
                cur.push(char::from(c));
            } else {
                if cur.len() >= 3 {
                    out.push(std::mem::take(&mut cur));
                }
                cur.clear();
            }
        }
    }
    out
}

/// What an ACIS description says of itself: SAT text (the version line, counts, product, ACIS
/// version and date, units) or SAB binary (its header strings), and how many records of each type.
fn acis(body: &[u8]) -> Value {
    let binary = body.starts_with(b"ACIS BinaryFile") || body.starts_with(b"ASM BinaryFile");
    let mut types: BTreeMap<String, usize> = BTreeMap::new();
    let header: Vec<String>;
    if binary {
        // Header: the magic, four 32-bit numbers, then tagged strings (product, ACIS version,
        // date), then the units and tolerances as doubles. Records: tag 0x0E is a sub-type
        // ("plane" in "plane-surface"), 0x0D the type that ends it; both a length byte and text.
        let mut h = Vec::new();
        let mut i = 0usize;
        let mut prefix: Vec<String> = Vec::new();
        while i + 2 <= body.len() {
            let tag = body[i];
            if matches!(tag, 0x07 | 0x0D | 0x0E) {
                let n = usize::from(body[i + 1]);
                if let Some(s) = body.get(i + 2..i + 2 + n)
                    && let Ok(s) = std::str::from_utf8(s)
                    && n > 0
                    && s.bytes().all(|c| (b' '..=b'~').contains(&c))
                {
                    match tag {
                        0x07 if h.len() < 3 => h.push(s.to_string()),
                        0x0E => prefix.push(s.to_string()),
                        0x0D => {
                            prefix.push(s.to_string());
                            *types.entry(prefix.join("-")).or_insert(0) += 1;
                            prefix.clear();
                        }
                        _ => {}
                    }
                    i += 2 + n;
                    continue;
                }
            }
            i += 1;
        }
        let magic: String = body.iter().take(15).map(|&c| char::from(c)).collect();
        header = std::iter::once(magic).chain(h).collect();
    } else {
        let text = String::from_utf8_lossy(body);
        let mut lines = text.lines();
        header = lines.by_ref().take(3).map(|l| l.chars().take(160).collect()).collect();
        // Records end with `#`; each starts with its type, after an optional `-N` index.
        let rest: String = text.lines().skip(3).collect::<Vec<_>>().join(" ");
        for rec in rest.split('#') {
            let mut words = rec.split_whitespace();
            let mut w = words.next().unwrap_or("");
            if w.starts_with('-') && w[1..].chars().all(|c| c.is_ascii_digit()) {
                w = words.next().unwrap_or("");
            }
            if !w.is_empty() && w.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) {
                let t = if w.len() > 40 { "?" } else { w };
                *types.entry(t.to_string()).or_insert(0) += 1;
            }
        }
    }
    json!({ "binary": binary, "bytes": body.len(), "header": header, "records": types })
}

/// Entities per DXF type in model space, paper space and blocks, as DraftCraft reads them.
fn kinds(d: &Drawing) -> BTreeMap<String, usize> {
    let mut m = BTreeMap::new();
    let mut add = |k: &EntityKind, space: &str| *m.entry(format!("{space}:{}", k.dxf_name())).or_insert(0) += 1;
    d.model.iter().for_each(|e| add(&e.kind, "model"));
    d.layouts.iter().for_each(|l| l.entities.iter().for_each(|e| add(&e.kind, "paper")));
    d.blocks.values().for_each(|b| b.entities.iter().for_each(|e| add(&e.kind, "block")));
    m
}

/// The 3D content of a drawing: solids (with their modeler headers), 3D-only entity types, and
/// whether anything stands off the XY plane (an elevation, a thickness, a tilted extrusion, or a
/// Z coordinate), judged from the entities' serialised geometry.
fn three_d(d: &Drawing) -> Value {
    let mut solids = Vec::new();
    let mut types: BTreeMap<String, usize> = BTreeMap::new();
    let mut off_plane: BTreeMap<String, usize> = BTreeMap::new();
    let all = d.model.iter().chain(d.layouts.iter().flat_map(|l| l.entities.iter())).chain(d.blocks.values().flat_map(|b| b.entities.iter()));
    for e in all {
        let name = e.kind.dxf_name().to_string();
        match &e.kind {
            EntityKind::Solid3d(s) => {
                if solids.len() < 20 {
                    solids.push(json!({ "type": name, "faces": s.faces, "edges": s.edges, "volume": s.volume, "acis": acis(&s.body) }));
                }
                *types.entry(name.clone()).or_insert(0) += 1;
            }
            EntityKind::Region(_) | EntityKind::PolyfaceMesh(_) | EntityKind::Face3d(_) | EntityKind::Polyline3d(_) => {
                *types.entry(name.clone()).or_insert(0) += 1;
            }
            EntityKind::Unknown(u) => {
                let n = format!("{u:?}");
                for t in ["SURFACE", "MESH", "3DSOLID", "BODY", "REGION"] {
                    if n.contains(&format!("\"{t}")) || n.contains(t) {
                        *types.entry(format!("unknown:{name}")).or_insert(0) += 1;
                        break;
                    }
                }
            }
            _ => {}
        }
        // Off the plane: any 3-number array whose last number isn't 0 (points), or an extrusion
        // that isn't +Z, or a thickness or elevation, in the entity's serialised form.
        let v = serde_json::to_value(&e.kind).unwrap_or(Value::Null);
        if off(&v) {
            *off_plane.entry(name).or_insert(0) += 1;
        }
    }
    // From AutoCAD 2013 on the modeler data is in the data store (DWG) or the ACDSDATA section
    // (DXF): one record per solid, its bytes on 310 groups in hex.
    let mut stored = Vec::new();
    for rec in draftcraft_doc::foreign::data_store_records(&d.foreign.data_store) {
        let hex: String = rec.iter().filter(|t| t.code == 310).map(|t| t.value.trim()).collect();
        let bytes: Vec<u8> = (0..hex.len() / 2).filter_map(|i| hex.get(2 * i..2 * i + 2).and_then(|h| u8::from_str_radix(h, 16).ok())).collect();
        if !bytes.is_empty() && stored.len() < 40 {
            stored.push(acis(&bytes));
        }
    }
    // Before 2013 the SAT text is on the entity (groups 1 and 3), kept as its groups.
    let all = d.model.iter().chain(d.layouts.iter().flat_map(|l| l.entities.iter())).chain(d.blocks.values().flat_map(|b| b.entities.iter()));
    for e in all {
        if let EntityKind::Unknown(u) = &e.kind {
            // DXF keeps SAT text with each character but the space as 159 minus its code.
            let sat: String = u
                .tags
                .iter()
                .filter(|t| t.code == 1 || t.code == 3)
                .map(|t| {
                    t.value
                        .chars()
                        .map(|c| if c == ' ' { c } else { char::from_u32(159u32.saturating_sub(u32::from(c))).unwrap_or(c) })
                        .collect::<String>()
                        + "\n"
                })
                .collect();
            if !sat.trim().is_empty() && stored.len() < 40 {
                stored.push(acis(sat.as_bytes()));
            }
        }
    }
    let z = |k: &str| d.header.get(k).map(|v| format!("{v:?}")).unwrap_or_default();
    json!({ "types": types, "off_plane": off_plane, "solids": solids, "acis": stored, "extmin": z("EXTMIN"), "extmax": z("EXTMAX") })
}

fn off(v: &Value) -> bool {
    match v {
        Value::Object(m) => m.iter().any(|(k, v)| {
            let k = k.to_ascii_lowercase();
            if (k == "thickness" || k == "elevation") && v.as_f64().is_some_and(|x| x.abs() > 1e-9) {
                return true;
            }
            if (k == "extrusion" || k == "normal")
                && let Some(a) = v.as_array()
                && a.len() == 3
            {
                let n: Vec<f64> = a.iter().filter_map(Value::as_f64).collect();
                if n.len() == 3 && (n[0].abs() > 1e-9 || n[1].abs() > 1e-9 || (n[2] - 1.0).abs() > 1e-9) {
                    return true;
                }
                return false;
            }
            if let Value::Object(p) = v
                && let Some(z) = p.get("z").and_then(Value::as_f64)
                && p.contains_key("x")
                && z.abs() > 1e-9
            {
                return true;
            }
            off(v)
        }),
        Value::Array(a) => {
            if a.len() == 3 && a.iter().all(Value::is_number) {
                return a.get(2).and_then(Value::as_f64).is_some_and(|z| z.abs() > 1e-9);
            }
            a.iter().any(off)
        }
        _ => false,
    }
}

/// Features the record of DWG support marks as not confirmed against a file AutoCAD saved, and
/// others worth knowing a corpus has: counted from the drawing read.
fn features(d: &Drawing) -> BTreeMap<String, usize> {
    let mut m: BTreeMap<String, usize> = BTreeMap::new();
    let mut add = |k: &str| *m.entry(k.to_string()).or_insert(0) += 1;
    let all = d.model.iter().chain(d.layouts.iter().flat_map(|l| l.entities.iter())).chain(d.blocks.values().flat_map(|b| b.entities.iter()));
    for e in all {
        let name = e.kind.dxf_name();
        let j = serde_json::to_string(&e.kind).unwrap_or_default().to_ascii_lowercase();
        match name {
            "HATCH" => {
                if j.contains("ellipticarc") {
                    add("hatch with an elliptic edge");
                }
                if j.contains("\"spline\"") {
                    add("hatch with a spline edge");
                }
                if j.contains("gradient\":{") {
                    add("gradient hatch");
                }
            }
            "DIMENSION" if j.contains("\"diameter\"") => add("diameter dimension"),
            "DIMENSION" if j.contains("\"arclength\"") => add("arc length dimension"),
            "DIMENSION" if j.contains("\"ordinate\"") => add("ordinate dimension"),
            "DIMENSION" if j.contains("\"angular3\"") || j.contains("\"angular\"") => add("angular dimension"),
            "INSERT" if j.contains("\"attribs\":[{") => add("block reference with attributes"),
            "MTEXT" if j.contains("\"background\":{") => add("mtext with a background"),
            "LEADER" | "MLINE" | "OLE2FRAME" | "ACAD_TABLE" | "MULTILEADER" | "IMAGE" | "WIPEOUT" | "TOLERANCE" | "SPLINE" | "ELLIPSE" | "HELIX"
            | "PDFUNDERLAY" | "ATTDEF" | "MINSERT" | "XLINE" | "RAY" | "TRACE" => add(name),
            _ => {}
        }
    }
    if d.mline_styles.iter().any(|s| !s.name.eq_ignore_ascii_case("standard")) {
        add("multiline style other than Standard");
    }
    for b in d.blocks.values() {
        if b.xref_path.is_some() {
            add("external reference");
        }
    }
    m
}

/// Read a drawing under `catch_unwind`: `Err` holds the refusal or the panic.
fn read(bytes: &[u8], name: &str) -> Result<Drawing, String> {
    match std::panic::catch_unwind(AssertUnwindSafe(|| draftcraft_io::read(bytes, name))) {
        Ok(Ok(d)) => Ok(d),
        Ok(Err(e)) => Err(format!("refused: {e}")),
        Err(p) => Err(format!(
            "PANIC: {}",
            p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default()
        )),
    }
}

/// The DWG container: version, maintenance, code page, classes (with their applications), every
/// object by type, and the application information strings (which program saved it).
fn dwg_facts(bytes: &[u8]) -> Value {
    match std::panic::catch_unwind(AssertUnwindSafe(|| draftcraft_dwg::file::DwgFile::open(bytes))) {
        Ok(Ok(f)) => {
            let mut types: BTreeMap<String, usize> = BTreeMap::new();
            for o in f.objects() {
                *types.entry(o.type_name.clone()).or_insert(0) += 1;
            }
            let classes: Vec<String> =
                f.classes().map(|c| format!("{} [{}]{}", c.dxf_name, c.app_name, if c.is_entity { " entity" } else { "" })).collect();
            let app = f.section("AcDb:AppInfo").map(strings).unwrap_or_default();
            json!({
                "container": "ok",
                "maintenance": f.maintenance,
                "codepage": f.codepage_name(),
                "objects": f.object_count(),
                "types": types,
                "classes": classes,
                "appinfo": app,
                "notes": f.notes,
            })
        }
        Ok(Err(e)) => json!({ "container": format!("refused: {e}") }),
        Err(_) => json!({ "container": "PANIC" }),
    }
}

/// What a DXF says of itself: binary or ASCII, `$ACADVER`, the comments (999), which sections it
/// has, and its census.
fn dxf_facts(bytes: &[u8]) -> Value {
    let binary = bytes.starts_with(b"AutoCAD Binary DXF");
    let mut facts = json!({ "binary": binary });
    if !binary {
        let text = String::from_utf8_lossy(bytes);
        let lines: Vec<&str> = text.lines().map(str::trim).collect();
        let mut comments = Vec::new();
        let mut sections = Vec::new();
        let mut acadver = String::new();
        let mut i = 0;
        while i + 1 < lines.len() {
            match (lines[i], lines[i + 1]) {
                ("999", c) if comments.len() < 3 => comments.push(c.to_string()),
                ("2", s) if i > 0 && lines[i - 1] == "SECTION" => sections.push(s.to_string()),
                ("9", "$ACADVER") => acadver = lines.get(i + 3).copied().unwrap_or("").to_string(),
                _ => {}
            }
            i += 2;
        }
        facts["comments"] = json!(comments);
        facts["sections"] = json!(sections);
        facts["acadver"] = json!(acadver);
    }
    if let Some(c) = draftcraft_io::roundtrip::census(bytes) {
        facts["census_entities"] = json!(c.entities);
        facts["census_block_entities"] = json!(c.block_entities);
        facts["census_objects"] = json!(c.objects);
    }
    facts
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
        let e = ext(&p);
        if e != "dwg" && e != "dxf" {
            continue;
        }
        let Ok(bytes) = std::fs::read(&p) else { continue };
        let rel = p.strip_prefix(&dir).unwrap_or(&p).to_string_lossy().to_string();
        let is_dwg = draftcraft_dwg::is_dwg(&bytes);
        let mut row = json!({
            "file": rel,
            "ext": e,
            "bytes": bytes.len(),
            "format": if is_dwg { "dwg" } else if bytes.starts_with(b"AutoCAD Binary DXF") { "dxf-binary" } else { "dxf" },
            "magic": String::from_utf8_lossy(bytes.get(..6).unwrap_or(&[])),
        });
        if is_dwg {
            row["dwg"] = dwg_facts(&bytes);
        } else {
            row["dxf"] = dxf_facts(&bytes);
        }
        let started = std::time::Instant::now();
        let name = if is_dwg { "f.dwg" } else { "f.dxf" };
        match read(&bytes, name) {
            Err(e) => row["read"] = json!(e),
            Ok(d) => {
                row["read"] = json!("ok");
                row["ms"] = json!(started.elapsed().as_millis());
                row["acadver"] = json!(d.header.get("ACADVER").and_then(draftcraft_doc::HVal::as_str));
                row["notes"] = json!(d.read_notes);
                row["kinds"] = json!(kinds(&d));
                row["layers"] = json!(d.layers.len());
                row["blocks"] = json!(d.blocks.len());
                row["layouts"] = json!(d.layouts.len());
                row["insunits"] = json!(d.header.get("INSUNITS").map(|v| format!("{v:?}")));
                row["3d"] = three_d(&d);
                row["features"] = json!(features(&d));
                if is_dwg && let Ok(Ok((_, unread))) = std::panic::catch_unwind(AssertUnwindSafe(|| draftcraft_io::dwg::read(&bytes))) {
                    row["unread"] = json!(unread.by_type);
                    row["orphans"] = json!(unread.orphans);
                }
                // A twin of the other format beside it: the two readings compared.
                if is_dwg {
                    let stem = p.file_stem().map(|s| s.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
                    let twin = p.parent().and_then(|dir| std::fs::read_dir(dir).ok()).and_then(|rd| {
                        rd.flatten()
                            .map(|e| e.path())
                            .find(|q| ext(q) == "dxf" && q.file_stem().is_some_and(|s| s.to_string_lossy().to_ascii_lowercase() == stem))
                    });
                    if let Some(q) = twin
                        && let Ok(tb) = std::fs::read(&q)
                    {
                        let mut t = json!({ "file": q.file_name().map(|s| s.to_string_lossy().to_string()) });
                        match read(&tb, "twin.dxf") {
                            Err(e) => t["read"] = json!(e),
                            Ok(x) => {
                                let cmp = draftcraft_io::roundtrip::compare(&x, &d, &draftcraft_io::roundtrip::Options::default());
                                let tot = cmp.total();
                                t["lost"] = json!(tot.lost);
                                t["added"] = json!(tot.added);
                                t["changed"] = json!(tot.changed);
                                t["by_category"] = json!(
                                    cmp.totals.iter().map(|(c, t)| (c.label().to_string(), [t.lost, t.added, t.changed])).collect::<BTreeMap<_, _>>()
                                );
                                t["first"] = json!(
                                    cmp.differences
                                        .iter()
                                        .take(40)
                                        .map(|d| format!(
                                            "[{}] {} {}: {}",
                                            d.category.label(),
                                            d.change.label(),
                                            d.place,
                                            d.detail.chars().take(240).collect::<String>()
                                        ))
                                        .collect::<Vec<_>>()
                                );
                                t["dxf_acadver"] = json!(x.header.get("ACADVER").and_then(draftcraft_doc::HVal::as_str));
                                t["dxf_kinds"] = json!(kinds(&x));
                            }
                        }
                        row["twin"] = t;
                    }
                }
            }
        }
        println!("{row}");
    }
}
