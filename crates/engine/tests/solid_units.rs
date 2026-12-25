//! A part keeps its size wherever it changes unit: an inch DWG from the first box to a STEP file,
//! and STEP, ACIS and NC1 files written from and read into a drawing in each unit.
#![cfg(feature = "solids")]

use draftcraft_engine::Session;
use draftcraft_engine::cmd::file::{IoHooks, base64_encode, set_io};
use draftcraft_engine::doc::{Drawing, EntityKind, Space};
use serde_json::json;

#[path = "support/temp_dir.rs"]
mod temp_dir;

const PI: f64 = std::f64::consts::PI;

/// INSUNITS, the unit, its size in millimetres, and how many units long the test part is.
const UNITS: &[(i64, &str, f64, f64)] = &[
    (1, "inch", 25.4, 10.0),
    (2, "foot", 304.8, 10.0),
    (3, "mile", 1_609_344.0, 1.0),
    (4, "millimetre", 1.0, 100.0),
    (5, "centimetre", 10.0, 10.0),
    (6, "metre", 1000.0, 10.0),
    (7, "kilometre", 1e6, 1.0),
    (8, "microinch", 2.54e-5, 1e6),
    (9, "mil", 0.0254, 1000.0),
    (10, "yard", 914.4, 10.0),
    (13, "micron", 1e-3, 1e4),
    (14, "decimetre", 100.0, 10.0),
    (15, "decametre", 1e4, 10.0),
    (16, "hectometre", 1e5, 10.0),
    (21, "US survey foot", 1_200_000.0 / 3937.0, 10.0),
    (22, "US survey inch", 100_000.0 / 3937.0, 10.0),
    (23, "US survey yard", 3_600_000.0 / 3937.0, 10.0),
    (24, "US survey mile", 6_336_000_000.0 / 3937.0, 1.0),
];

fn hooks() {
    fn read(bytes: &[u8], name: &str) -> Result<Drawing, String> {
        draftcraft_io::read(bytes, name).map_err(|e| e.to_string())
    }
    fn write(d: &Drawing, name: &str) -> Result<Vec<u8>, String> {
        draftcraft_io::write(d, name).map_err(|e| e.to_string())
    }
    set_io(IoHooks { read, write, plot: None });
}

/// A new drawing in unit `insunits`, metric or imperial (MEASUREMENT 1 or 0).
fn drawing(insunits: i64, measurement: i64) -> Session {
    hooks();
    let mut s = Session::new();
    let h = &mut s.doc_mut().unwrap().header;
    h.set_i64("INSUNITS", insunits);
    h.set_i64("MEASUREMENT", measurement);
    s
}

/// How long the drawing is along X, in its own units.
fn length(s: &Session) -> f64 {
    let e = s.doc().unwrap().extents(&Space::Model);
    e.max.x - e.min.x
}

fn volume(s: &Session) -> f64 {
    s.doc().unwrap().model.iter().filter_map(|e| if let EntityKind::Solid3d(so) = &e.kind { Some(so.volume) } else { None }).sum()
}

fn only_solid(s: &Session) -> String {
    let all: Vec<String> = s.doc().unwrap().model.iter().filter(|e| matches!(e.kind, EntityKind::Solid3d(_))).map(|e| e.handle.hex()).collect();
    assert_eq!(all.len(), 1, "one solid");
    all[0].clone()
}

/// Drill a hole of radius `r` at (`x`, `y`) through the drawing's one solid, which is `t` thick.
fn drill(s: &mut Session, x: f64, y: f64, r: f64, t: f64) {
    let plate = only_solid(s);
    let tool = s.execute("cylinder", &json!({ "center": [x, y, -t], "radius": r, "height": 3.0 * t })).unwrap();
    let tool = tool["handle"].as_str().unwrap().to_string();
    s.execute("subtract", &json!({ "from": [plate], "remove": [tool] })).unwrap();
}

/// Export `from`'s solids in `format` and import them into `to`.
fn pass(from: &mut Session, to: &mut Session, format: &str) -> Result<(), String> {
    let r = from.execute("export", &json!({ "format": format })).map_err(|e| format!("export: {e}"))?;
    let data = r["data"].as_str().ok_or("export gave no data")?;
    to.execute("import", &json!({ "data": data, "name": format!("part.{format}") })).map_err(|e| format!("import: {e}"))?;
    Ok(())
}

/// How far `got` is from `want`, as a share of it.
fn off(got: f64, want: f64) -> f64 {
    (got / want - 1.0).abs()
}

fn check(what: &str, s: &Session, len: f64, vol: f64) {
    let (l, v) = (off(length(s), len), off(volume(s), vol));
    println!("  {what:<46} length off by {l:.1e}, volume off by {v:.1e}");
    assert!(l < 1e-9 && v < 1e-6, "{what}: length {} for {len}, volume {} for {vol}", length(s), volume(s));
}

#[test]
fn an_inch_dwg_keeps_its_solid_exact_from_the_first_box_to_a_step_file() {
    println!("\nA 4 x 3 x 1/2 inch plate");
    let mut s = drawing(1, 0);
    s.execute("box", &json!({ "corner1": [0, 0, 0], "corner2": [4, 3, 0.5] })).unwrap();
    check("box", &s, 4.0, 6.0);
    drill(&mut s, 1.5, 1.5, 0.1875, 0.5);
    let mut want = 6.0 - PI * 0.1875f64.powi(2) * 0.5;
    check("with a 3/8 hole", &s, 4.0, want);
    let h = only_solid(&s);
    s.execute("filletedge", &json!({ "handle": h, "edges": [[0, 0, 0.25]], "radius": 0.25 })).unwrap();
    want -= (1.0 - PI / 4.0) * 0.0625 * 0.5;
    check("with a corner rounded at 1/4", &s, 4.0, want);
    for name in ["plate.dxf", "plate.dwg"] {
        let file = draftcraft_io::write(s.doc().unwrap(), name).unwrap();
        let mut t = Session::new();
        t.execute("open", &json!({ "data": base64_encode(&file), "name": name })).unwrap();
        let h = &t.doc().unwrap().header;
        assert_eq!((h.i64("INSUNITS", -1), h.i64("MEASUREMENT", -1)), (1, 0), "{name}: still an inch drawing");
        check(&format!("{name}: saved and opened"), &t, 4.0, want);
        drill(&mut t, 3.0, 2.0, 0.25, 0.5);
        let want = want - PI * 0.0625 * 0.5;
        check(&format!("{name}: then a 1/2 hole"), &t, 4.0, want);
        let (mut mm, mut inch) = (drawing(4, 1), drawing(1, 0));
        pass(&mut t, &mut mm, "step").unwrap();
        check(&format!("{name}: STEP into a millimetre drawing"), &mm, 101.6, want * 25.4f64.powi(3));
        pass(&mut mm, &mut inch, "step").unwrap();
        check(&format!("{name}: STEP back into an inch drawing"), &inch, 4.0, want);
    }
}

#[test]
fn a_part_that_goes_back_and_forth_between_inches_and_millimetres_stays_the_same() {
    println!("\nTen trips from inches to millimetres and back");
    for format in ["step", "sab"] {
        let mut s = drawing(1, 0);
        s.execute("box", &json!({ "corner1": [0, 0, 0], "corner2": [4, 3, 0.5] })).unwrap();
        drill(&mut s, 1.5, 1.5, 0.1875, 0.5);
        for _ in 0..10 {
            for (unit, measurement) in [(4, 1), (1, 0)] {
                let mut t = drawing(unit, measurement);
                pass(&mut s, &mut t, format).unwrap();
                s = t;
            }
        }
        check(format, &s, 4.0, 6.0 - PI * 0.1875f64.powi(2) * 0.5);
    }
}

/// AutoCAD scales what INSERT places by the two drawings' INSUNITS.
#[test]
fn a_drawing_placed_in_a_drawing_of_another_unit_keeps_its_size() {
    println!("\nA 101.6 mm (4 inch) part placed with INSERT: length in inches");
    let dir = temp_dir::TempDir::new("solid-units");
    let mut bad = Vec::new();
    for (from, name, long) in [((4, 1), "millimetre", 101.6), ((1, 0), "inch", 4.0)] {
        let mut s = drawing(from.0, from.1);
        s.execute("box", &json!({ "corner1": [0, 0, 0], "corner2": [long, long / 2.0, long / 4.0] })).unwrap();
        let file = dir.file(&format!("{name}.dxf"), draftcraft_io::write(s.doc().unwrap(), "part.dxf").unwrap());
        for (to, into, want) in [((1, 0), "inch", 4.0), ((4, 1), "millimetre", 101.6)] {
            let mut t = drawing(to.0, to.1);
            t.execute("insert", &json!({ "file": file, "at": [0, 0] })).unwrap();
            println!("  a {name} drawing into an {into} drawing: {} for {want}", length(&t));
            if off(length(&t), want) > 1e-9 {
                bad.push(format!("{name} into {into}: {} for {want}", length(&t)));
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

/// The size a part comes out at, as a share of its true size: written from a drawing of the unit
/// and read into a millimetre drawing, and the other way round.
fn out_and_in(unit: i64, measurement: i64, mm: f64, len: f64, format: &str) -> Result<(f64, f64), String> {
    let part = |s: &mut Session, l: f64| {
        s.execute("box", &json!({ "corner1": [0, 0, 0], "corner2": [l, 0.6 * l, 0.1 * l] })).map(|_| ()).map_err(|e| format!("box: {e}"))
    };
    let (mut s, mut t) = (drawing(unit, measurement), drawing(4, 1));
    part(&mut s, len)?;
    pass(&mut s, &mut t, format)?;
    let out = length(&t) / (len * mm);
    let (mut s, mut t) = (drawing(4, 1), drawing(unit, measurement));
    part(&mut s, len * mm)?;
    pass(&mut s, &mut t, format)?;
    Ok((out, length(&t) / len))
}

/// A 200 × 100 × 10 mm plate as an NC1 file, the same way.
fn nc1_out_and_in(unit: i64, measurement: i64, mm: f64) -> Result<(f64, f64), String> {
    let plate = |s: &mut Session, k: f64| -> Result<String, String> {
        let corners = json!([[0.0, 0.0], [200.0 * k, 0.0], [200.0 * k, 100.0 * k], [0.0, 100.0 * k]]);
        s.execute("pline", &json!({ "vertices": corners, "closed": true })).map_err(|e| format!("pline: {e}"))?;
        let r = s.execute("nc1out", &json!({ "thickness": 10.0 * k })).map_err(|e| format!("nc1out: {e}"))?;
        r["text"].as_str().map(str::to_string).ok_or_else(|| "nc1out gave no text".to_string())
    };
    let text = plate(&mut drawing(unit, measurement), 1.0 / mm)?;
    let part = draftcraft_dstv::read_nc1(&text).map_err(|e| format!("{e:?}"))?;
    let outline = draftcraft_dstv::Plate::new(&part, None).map_err(|e| format!("{e:?}"))?.outline;
    let out = draftcraft_dstv::plate::plate_extent(&outline).0 / 200.0;
    let text = plate(&mut drawing(4, 1), 1.0)?;
    let mut t = drawing(unit, measurement);
    t.execute("import", &json!({ "data": base64_encode(text.as_bytes()), "name": "plate.nc1" })).map_err(|e| format!("import: {e}"))?;
    Ok((out, length(&t) * mm / 200.0))
}

#[test]
fn a_part_keeps_its_size_in_and_out_of_a_drawing_in_any_unit() {
    let mut bad = Vec::new();
    println!("\nSize as a share of the true size, out of / into the drawing\n{:<28}{:>22}{:>22}{:>22}{:>22}", "", "step", "sab", "sat", "nc1");
    for &(unit, name, mm, len) in UNITS {
        for (measurement, kind) in [(0, "imperial"), (1, "metric")] {
            let mut row = format!("{:<28}", format!("{name}, {kind}"));
            for format in ["step", "sab", "sat", "nc1"] {
                let r = match format {
                    // A plate for a machine is not drawn in kilometres or miles.
                    "nc1" if mm > 1e4 => {
                        row += &format!("{:>22}", "-");
                        continue;
                    }
                    "nc1" => nc1_out_and_in(unit, measurement, mm),
                    _ => out_and_in(unit, measurement, mm, len, format),
                };
                // An NC1 file has two decimals of a millimetre.
                let most = if format == "nc1" { 1e-4 } else { 1e-9 };
                match r {
                    Ok((out, into)) => {
                        row += &format!("{:>22}", format!("{out:.4} / {into:.4}"));
                        if off(out, 1.0) > most || off(into, 1.0) > most {
                            bad.push(format!("{name}, {kind}, {format}: out {out}, in {into}"));
                        }
                    }
                    Err(e) => {
                        row += &format!("{:>22}", "FAILED");
                        bad.push(format!("{name}, {kind}, {format}: {e}"));
                    }
                }
            }
            println!("{row}");
        }
    }
    bad.iter().for_each(|b| println!("  {b}"));
    assert!(bad.is_empty(), "{} of the ways in or out change the size", bad.len());
}

/// Pasted from an open drawing, and IMPORT of a DWG or DXF: the solid is scaled in all three
/// directions, not flattened.
#[test]
fn a_solid_pasted_or_imported_into_a_drawing_of_another_unit_keeps_its_size() {
    println!("\nA 101.6 x 50.8 x 25.4 mm box in an inch drawing");
    let millimetres = || {
        let mut s = drawing(4, 1);
        s.execute("box", &json!({ "corner1": [0, 0, 0], "corner2": [101.6, 50.8, 25.4] })).unwrap();
        s
    };
    for command in ["pasteclip", "pasteorig"] {
        let mut s = millimetres();
        let h = only_solid(&s);
        s.execute("copyclip", &json!({ "handles": [h] })).unwrap();
        s.execute("new", &json!({})).unwrap();
        s.doc_mut().unwrap().header.set_i64("INSUNITS", 1);
        s.execute(command, &json!({})).unwrap();
        check(command, &s, 4.0, 8.0);
    }
    for name in ["box.dxf", "box.dwg"] {
        let file = draftcraft_io::write(millimetres().doc().unwrap(), name).unwrap();
        let mut s = drawing(1, 0);
        s.execute("import", &json!({ "data": base64_encode(&file), "name": name })).unwrap();
        check(name, &s, 4.0, 8.0);
    }
}

/// A solid too large for the drawing's unit is refused, and nothing is added.
#[test]
fn a_solid_past_the_limits_in_the_drawings_unit_is_refused() {
    let mut s = drawing(6, 1);
    s.execute("box", &json!({ "corner1": [0, 0, 0], "corner2": [100, 50, 25] })).unwrap();
    let h = only_solid(&s);
    let file = draftcraft_io::write(s.doc().unwrap(), "box.dxf").unwrap();
    s.execute("copyclip", &json!({ "handles": [h] })).unwrap();
    s.execute("new", &json!({})).unwrap();
    // 100 m is 1e8 microns.
    s.doc_mut().unwrap().header.set_i64("INSUNITS", 13);
    assert!(s.execute("pasteclip", &json!({ "at": [0, 0] })).unwrap_err().to_string().contains("too large"));
    assert!(s.execute("import", &json!({ "data": base64_encode(&file), "name": "box.dxf" })).unwrap_err().to_string().contains("too large"));
    assert!(s.doc().unwrap().model.is_empty());
}
