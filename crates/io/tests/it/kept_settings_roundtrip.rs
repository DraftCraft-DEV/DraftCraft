//! Settings a drawing was read with are saved back as they were, in DXF and DWG: header
//! variables DraftCraft doesn't model (`$ISOLINES`, `$STYLESHEET`, the paper limits, `$TILEMODE`),
//! the current multiline style's name as the file spells it, and the spelling of the Continuous
//! linetype (`CONTINUOUS` in older files). Each used to come back as the default.

use draftcraft_doc::{Drawing, HVal};
use draftcraft_geom::Vec3;
use draftcraft_io::{read, read_dxf, write, write_dxf};

fn both(d: &Drawing) -> [(&'static str, Drawing); 2] {
    let dxf = read_dxf(write_dxf(d).as_bytes()).unwrap();
    let dwg = read(&write(d, "x.dwg").unwrap(), "x.dwg").unwrap();
    [("DXF", dxf), ("DWG", dwg)]
}

#[test]
fn header_settings_read_from_a_file_are_saved_back() {
    let mut d = Drawing::new_metric();
    d.header.set_i64("ISOLINES", 12);
    d.header.set_str("STYLESHEET", "monochrome.ctb");
    d.header.set_i64("XCLIPFRAME", 2);
    d.header.set("PLIMMAX", HVal::Point(Vec3::new(841.0, 594.0, 0.0)));
    d.header.set_i64("TILEMODE", 0);
    d.header.set_f64("CHAMFERC", 7.5);
    for (how, b) in both(&d) {
        assert_eq!(b.header.i64("ISOLINES", 0), 12, "{how}");
        assert_eq!(b.header.str("STYLESHEET", ""), "monochrome.ctb", "{how}");
        assert_eq!(b.header.i64("XCLIPFRAME", 0), 2, "{how}");
        assert_eq!(b.header.i64("TILEMODE", 1), 0, "{how}");
        assert_eq!(b.header.get("CHAMFERC").and_then(HVal::as_f64), Some(7.5), "{how}");
        match b.header.get("PLIMMAX") {
            Some(HVal::Point(p)) => assert_eq!((p.x, p.y), (841.0, 594.0), "{how}"),
            v => panic!("{how}: PLIMMAX {v:?}"),
        }
    }
}

#[test]
fn the_current_multiline_style_keeps_the_files_spelling() {
    // AutoCAD keys STANDARD as "Standard" in the multiline style dictionary, and $CMLSTYLE names
    // the style by that key.
    let mut d = Drawing::new_metric();
    d.header.set_str("CMLSTYLE", "Standard");
    for (how, b) in both(&d) {
        assert_eq!(b.header.str("CMLSTYLE", ""), "Standard", "{how}");
    }
}

#[test]
fn an_older_files_continuous_linetype_keeps_its_spelling() {
    let text = "0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLTYPE\n70\n1\n\
        0\nLTYPE\n2\nCONTINUOUS\n70\n0\n3\nSolid line\n72\n65\n73\n0\n40\n0\n0\nENDTAB\n\
        0\nTABLE\n2\nLAYER\n70\n1\n0\nLAYER\n2\nCUT\n70\n0\n62\n1\n6\nCONTINUOUS\n0\nENDTAB\n0\nENDSEC\n0\nEOF\n";
    let d = read_dxf(text.as_bytes()).unwrap();
    let names = |d: &Drawing| {
        let lt = d.linetypes.iter().filter(|l| l.name.eq_ignore_ascii_case("continuous")).map(|l| l.name.clone()).collect::<Vec<_>>();
        let layers = ["0", "CUT"].map(|n| d.layer(n).map(|l| l.linetype.clone()).unwrap_or_default());
        (lt, layers)
    };
    let want = (vec!["CONTINUOUS".to_string()], ["CONTINUOUS".to_string(), "CONTINUOUS".to_string()]);
    assert_eq!(names(&d), want, "as read");
    for (how, b) in both(&d) {
        assert_eq!(names(&b), want, "{how}");
    }
}

/// Header variables the DWG reader keeps that the DXF writer had no entry for: AutoCAD's
/// dimension settings that are not a style's, the limit checks, text quality and stacking, and
/// paper space's UCS with the orthographic origins. A DWG saved as DXF lost them (all 661
/// DWGs of the corpus). A UCS name is written only when the drawing has that UCS.
#[test]
fn more_header_settings_survive_dxf_and_dwg() {
    let mut d = Drawing::new_metric();
    d.header.set_i64("DIMASO", 0);
    d.header.set_i64("DIMUPT", 1);
    d.header.set_f64("DIMMZF", 25.0);
    d.header.set_str("DIMMZS", "mm");
    d.header.set_i64("LIMCHECK", 1);
    d.header.set_i64("TEXTQLTY", 75);
    d.header.set_i64("TSTACKSIZE", 60);
    d.header.set("PUCSORG", HVal::Point(Vec3::new(10.0, 20.0, 0.0)));
    d.header.set("UCSORGTOP", HVal::Point(Vec3::new(0.0, 0.0, 5.0)));
    d.header.set_i64("PUCSORTHOVIEW", 1);
    d.header.set_str("PUCSNAME", "NO SUCH UCS");
    for (how, b) in both(&d) {
        assert_eq!(b.header.i64("DIMASO", 1), 0, "{how}");
        assert_eq!(b.header.i64("DIMUPT", 0), 1, "{how}");
        assert_eq!(b.header.get("DIMMZF").and_then(HVal::as_f64), Some(25.0), "{how}");
        assert_eq!(b.header.str("DIMMZS", ""), "mm", "{how}");
        assert_eq!(b.header.i64("LIMCHECK", 0), 1, "{how}");
        assert_eq!(b.header.i64("TEXTQLTY", 0), 75, "{how}");
        assert_eq!(b.header.i64("TSTACKSIZE", 0), 60, "{how}");
        assert_eq!(b.header.i64("PUCSORTHOVIEW", 0), 1, "{how}");
        assert!(matches!(b.header.get("PUCSORG"), Some(HVal::Point(p)) if (p.x, p.y) == (10.0, 20.0)), "{how}");
        assert!(matches!(b.header.get("UCSORGTOP"), Some(HVal::Point(p)) if p.z == 5.0), "{how}");
    }
    let text = write_dxf(&d);
    assert!(!text.contains("NO SUCH UCS"), "a UCS name the drawing has no UCS for");
    // And a DWG saved as DXF.
    let dwg = read(&write(&d, "x.dwg").unwrap(), "x.dwg").unwrap();
    let back = read_dxf(write_dxf(&dwg).as_bytes()).unwrap();
    assert_eq!(back.header.i64("TEXTQLTY", 0), 75, "DWG, then DXF");
    assert_eq!(back.header.i64("DIMASO", 1), 0, "DWG, then DXF");
}
