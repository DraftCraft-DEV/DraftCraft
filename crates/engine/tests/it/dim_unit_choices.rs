//! Units choices for dimensions: a units preset sets a style's format in one pick from the
//! drawing's units, Properties formats selected dimensions with standard per-dimension overrides
//! (which a saved DWG or DXF keeps), and OSOPTIONS says what object snaps ignore.

use draftcraft_engine::Session;
use draftcraft_engine::doc::{Dimension, EntityKind, Handle};
use serde_json::json;

fn dim(s: &mut Session, length: f64, y: f64) -> Handle {
    let r = s.execute("dimlinear", &json!({ "p1": [0, y], "p2": [length, y], "at": [5, y + 2.0] })).unwrap();
    Handle::parse_hex(r["handle"].as_str().unwrap()).unwrap()
}

fn dimension(s: &Session, h: Handle) -> Dimension {
    match s.doc().unwrap().entity(h).map(|e| e.kind.clone()) {
        Some(EntityKind::Dimension(dm)) => dm,
        other => panic!("not a dimension: {other:?}"),
    }
}

fn text(s: &Session, h: Handle) -> String {
    draftcraft_render::dimension_in(s.doc().unwrap(), &dimension(s, h)).value
}

/// `s`'s drawing saved as `name` (a .dwg or .dxf) and opened again.
fn reopened(s: &Session, name: &str) -> Session {
    let bytes = draftcraft_io::write(s.doc().unwrap(), name).unwrap();
    let d = draftcraft_io::read(&bytes, name).unwrap();
    let mut r = Session::empty();
    r.open_drawing(d, "reopened", None);
    r
}

#[test]
fn a_units_preset_reads_the_drawings_units() {
    // A millimeter drawing dimensioned in feet and inches: 254 mm is 10 inches.
    let mut s = Session::new();
    s.execute("setvar", &json!({ "name": "INSUNITS", "value": 4 })).unwrap();
    let h = dim(&mut s, 254.0, 0.0);
    s.execute("dimstyle", &json!({ "name": "Standard", "unitsPreset": "architectural" })).unwrap();
    assert_eq!(text(&s, h), "10\"");
    // Millimeters with the unit shown.
    s.execute("dimstyle", &json!({ "name": "Standard", "unitsPreset": "millimeters" })).unwrap();
    assert_eq!(text(&s, h), "254 mm");
    // Fields given with a preset change what it sets.
    s.execute("dimstyle", &json!({ "name": "Standard", "unitsPreset": "millimeters", "DIMZIN": 0 })).unwrap();
    assert_eq!(text(&s, h), "254.0 mm");
    // And inches beside them, as alternate units.
    s.execute("dimstyle", &json!({ "name": "Standard", "unitsPreset": "millimeters", "altUnitsPreset": "fractional-inches" })).unwrap();
    assert_eq!(text(&s, h), "254 mm [10\"]");
    // An unknown preset changes nothing.
    assert!(s.execute("dimstyle", &json!({ "name": "Standard", "unitsPreset": "cubits" })).is_err());
    assert_eq!(text(&s, h), "254 mm [10\"]");
}

#[test]
fn a_units_preset_never_converts_a_unitless_drawing() {
    // INSUNITS 0 (common in DXF files): the numbers are whatever the author drew in, so
    // "Millimeters" shows them as they are rather than 25.4 times larger.
    let mut s = Session::new();
    s.execute("setvar", &json!({ "name": "INSUNITS", "value": 0 })).unwrap();
    let h = dim(&mut s, 254.0, 0.0);
    s.execute("dimstyle", &json!({ "name": "Standard", "unitsPreset": "millimeters" })).unwrap();
    assert_eq!(text(&s, h), "254 mm");
    let st = s.doc().unwrap().dim_style("Standard").cloned().unwrap();
    assert_eq!(st.linear_factor, 1.0);
    // Architectural reads the numbers as inches.
    s.execute("dimstyle", &json!({ "name": "Standard", "unitsPreset": "architectural" })).unwrap();
    assert_eq!(text(&s, h), "21'-2\"");
    // A preset that names the unit it converts from still converts.
    s.execute("dimstyle", &json!({ "name": "Standard", "unitsPreset": "architectural-from-mm" })).unwrap();
    assert_eq!(text(&s, h), "10\"");
}

#[test]
fn properties_format_dimensions_with_overrides_a_saved_file_keeps() {
    let mut s = Session::new();
    let a = dim(&mut s, 10.4375, 0.0);
    let b = dim(&mut s, 20.5, 10.0);
    let c = dim(&mut s, 3.0, 20.0);
    let hs = json!([a.hex(), b.hex()]);
    s.execute("properties.set", &json!({ "handles": hs, "unitFormat": 5, "precision": 4, "unitMark": "\"" })).unwrap();
    assert_eq!(text(&s, a), "10 7/16\"");
    assert_eq!(text(&s, b), "20 1/2\"");
    assert_eq!(text(&s, c), "3.0000", "a dimension not selected is left alone");
    // Architectural prints its own marks: the inch mark is dropped rather than doubled.
    s.execute("properties.set", &json!({ "handles": [a.hex()], "unitFormat": 4 })).unwrap();
    assert_eq!(text(&s, a), "10 7/16\"");
    assert_eq!(dimension(&s, a).overrides.get("post"), Some(&json!("")));
    // A stacked fraction drawn diagonally, a tolerance and a text style.
    s.execute("style", &json!({ "name": "Dims", "font": "Arial" })).unwrap();
    s.execute("properties.set", &json!({ "handles": [b.hex()], "fractionFormat": 1, "toleranceMethod": "symmetrical", "textStyle": "Dims" }))
        .unwrap();
    let ov = dimension(&s, b).overrides;
    assert_eq!(ov.get("fractionFormat"), Some(&json!(1)));
    assert_eq!(ov.get("tolerance"), Some(&json!(true)));
    assert_eq!(ov.get("textStyle"), Some(&json!("Dims")));
    // The overrides are standard DSTYLE data (DIMTXSTY a handle in DWG): a saved DWG or DXF
    // keeps them, the empty DIMPOST of `a` included.
    for name in ["kept.dwg", "kept.dxf"] {
        let r = reopened(&s, name);
        assert_eq!(text(&r, a), "10 7/16\"", "{name}");
        let ov = dimension(&r, a).overrides;
        assert_eq!(ov.get("post"), Some(&json!("")), "{name}: {ov:?}");
        assert_eq!(ov.get("unitFormat").or(ov.get("linearUnit")).and_then(|v| v.as_u64()), Some(4), "{name}: {ov:?}");
        let tb = text(&r, b);
        assert!(tb.starts_with("20 1/2\"") && tb.contains('±'), "{name}: a symmetrical tolerance: {tb}");
        let ov = dimension(&r, b).overrides;
        assert_eq!(ov.get("fractionFormat").and_then(|v| v.as_u64()), Some(1), "{name}");
        assert_eq!(ov.get("textStyle"), Some(&json!("Dims")), "{name}");
    }
    // Basic (a negative DIMGAP) and limits (DIMLIM) are kept too.
    s.execute("properties.set", &json!({ "handles": [a.hex()], "toleranceMethod": "basic" })).unwrap();
    s.execute("properties.set", &json!({ "handles": [b.hex()], "toleranceMethod": "limits" })).unwrap();
    for name in ["methods.dwg", "methods.dxf"] {
        let r = reopened(&s, name);
        let method = |h| {
            let dm = dimension(&r, h);
            r.doc().unwrap().dim_style(&dm.style).cloned().unwrap_or_default().with_overrides(&dm.overrides).tolerance_method()
        };
        assert_eq!(method(a), draftcraft_engine::doc::dimunits::ToleranceMethod::Basic, "{name}");
        assert_eq!(method(b), draftcraft_engine::doc::dimunits::ToleranceMethod::Limits, "{name}");
    }
    // Bad values change nothing.
    for p in [json!({ "unitFormat": 9 }), json!({ "fractionFormat": 3 }), json!({ "unitMark": " furlongs" }), json!({ "toleranceMethod": "loose" })] {
        let mut p = p;
        p["handles"] = json!([c.hex()]);
        assert!(s.execute("properties.set", &p).is_err(), "{p}");
    }
    assert!(dimension(&s, c).overrides.is_empty());
}

#[test]
fn osoptions_says_what_object_snaps_ignore() {
    let mut s = Session::new();
    let read = |s: &mut Session| s.execute("getvar", &json!({ "name": "OSOPTIONS" })).unwrap()["value"].clone();
    // Hatches and dimension extension lines are ignored out of the box.
    assert_eq!(read(&mut s), json!(5));
    assert_eq!(s.settings.snap_extras(), 0);
    s.execute("setvar", &json!({ "name": "OSOPTIONS", "value": 0 })).unwrap();
    assert!(s.settings.osnaphatch && s.settings.osnap_dim_ext);
    assert_eq!(s.settings.snap_extras(), draftcraft_engine::snap::mode::HATCH | draftcraft_engine::snap::mode::DIM_EXT);
    // OSNAPHATCH is bit 1 seen the other way round.
    s.execute("setvar", &json!({ "name": "OSNAPHATCH", "value": 0 })).unwrap();
    assert_eq!(read(&mut s), json!(1));
    assert!(s.execute("setvar", &json!({ "name": "OSOPTIONS", "value": 8 })).is_err());
    // Bit 2 (negative Z in a dynamic UCS) does nothing here but reads back as set.
    for v in [2, 3, 7] {
        s.execute("setvar", &json!({ "name": "OSOPTIONS", "value": v })).unwrap();
        assert_eq!(read(&mut s), json!(v));
    }
    s.execute("setvar", &json!({ "name": "OSOPTIONS", "value": 1 })).unwrap();
    // A profile setting, kept between sessions.
    let saved = s.execute("options", &json!({ "OSOPTIONS": 4 })).unwrap();
    assert_eq!(saved["OSOPTIONS"], json!(4));
    let mut t = Session::new();
    draftcraft_engine::cmd::options::restore(&mut t, &saved);
    assert!(!t.settings.osnap_dim_ext && t.settings.osnaphatch);
}

#[test]
fn osoptions_lets_snaps_find_dimension_extension_lines() {
    use draftcraft_engine::snap::{self, mode};
    let mut s = Session::new();
    s.cmdline("dimlinear 0,0 10,0 5,-3").unwrap();
    // The extension line at x = 10 runs from just below the measured point past the dimension
    // line at y = -3: Nearest on it, a hair to its right.
    let nearest = |s: &Session| {
        let modes = mode::NEA | s.settings.snap_extras();
        snap::osnap(s.doc().unwrap(), &draftcraft_doc::Space::Model, draftcraft_geom::Vec2::new(10.01, -1.5), 0.05, modes, None, false)
    };
    assert!(nearest(&s).is_none(), "ignored out of the box");
    // OSOPTIONS 1: hatches still ignored, extension lines not.
    s.execute("setvar", &json!({ "name": "OSOPTIONS", "value": 1 })).unwrap();
    let hit = nearest(&s).map(|h| h.point);
    assert!(hit.is_some_and(|p| (p.x - 10.0).abs() < 1e-9 && (p.y + 1.5).abs() < 1e-6), "{hit:?}");
}
