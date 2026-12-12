//! Settings a drawing was read with are saved back as they were, in DXF and DWG: header
//! variables DraftCraft doesn't model (`$ISOLINES`, `$STYLESHEET`, the paper limits, `$TILEMODE`),
//! the current multiline style's name as the file spells it, and the spelling of the Continuous
//! linetype (`CONTINUOUS` in older files). Each used to come back as the default.

use draftcraft_doc::{Drawing, HVal, Ucs};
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
    d.layouts[0].ucs =
        Some(Ucs { name: String::new(), origin: Vec3::new(10.0, 20.0, 0.0), x_axis: Vec3::new(1.0, 0.0, 0.0), y_axis: Vec3::new(0.0, 1.0, 0.0) });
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

fn ucs(name: &str, origin: Vec3, x: Vec3, y: Vec3) -> Ucs {
    Ucs { name: name.to_string(), origin, x_axis: x, y_axis: y }
}

fn near(a: Option<&HVal>, b: Vec3) -> bool {
    matches!(a, Some(HVal::Point(p)) if (*p - b).len() < 1e-9)
}

/// Paper space's current UCS in the header ($PUCSORG, $PUCSXDIR, $PUCSYDIR, $PUCSNAME) is the
/// active layout's when saved, not the one read: after a UCS change in the layout, or a change of
/// active layout, the values read described a UCS that is no longer current. A DWG keeps each
/// layout's UCS too, so the header and the layouts agree after a round trip.
#[test]
fn paper_space_ucs_in_the_header_is_the_active_layouts() {
    let rotated = ucs("SITE", Vec3::new(5.0, 7.0, 0.0), Vec3::new(0.0, 1.0, 0.0), Vec3::new(-1.0, 0.0, 0.0));
    let mut d = Drawing::new_metric();
    d.ucss.push(rotated.clone());
    // As read: Layout1 was active in SITE; then the user went to World in it.
    d.header.set("PUCSORG", HVal::Point(rotated.origin));
    d.header.set("PUCSXDIR", HVal::Point(rotated.x_axis));
    d.header.set("PUCSYDIR", HVal::Point(rotated.y_axis));
    d.header.set_str("PUCSNAME", "SITE");
    d.active_layout = Some("Layout1".to_string());
    for (how, b) in both(&d) {
        assert!(near(b.header.get("PUCSORG"), Vec3::ZERO), "{how}: World's origin");
        assert!(near(b.header.get("PUCSXDIR"), Vec3::new(1.0, 0.0, 0.0)), "{how}");
        assert_eq!(b.header.str("PUCSNAME", ""), "", "{how}: World is unnamed");
    }
    // Layout2, in SITE, made active: the header follows it, and each layout keeps its own UCS.
    d.layouts[1].ucs = Some(rotated.clone());
    d.active_layout = Some("Layout2".to_string());
    for (how, b) in both(&d) {
        assert!(near(b.header.get("PUCSORG"), rotated.origin), "{how}");
        assert!(near(b.header.get("PUCSXDIR"), rotated.x_axis), "{how}");
        assert!(near(b.header.get("PUCSYDIR"), rotated.y_axis), "{how}");
        assert_eq!(b.header.str("PUCSNAME", ""), "SITE", "{how}");
        let l2 = b.layouts.iter().find(|l| l.name == "Layout2").and_then(|l| l.ucs.clone());
        assert_eq!(l2.map(|u| (u.name, u.origin)), Some(("SITE".to_string(), rotated.origin)), "{how}: the layout's UCS");
        assert!(b.layouts.iter().find(|l| l.name == "Layout1").is_some_and(|l| l.ucs.is_none()), "{how}");
    }
    // A layout UCS that is no longer the named one's frame is written unnamed.
    if let Some(u) = d.layouts[1].ucs.as_mut() {
        u.origin = Vec3::new(9.0, 9.0, 0.0);
    }
    for (how, b) in both(&d) {
        assert_eq!(b.header.str("PUCSNAME", ""), "", "{how}");
        assert!(near(b.header.get("PUCSORG"), Vec3::new(9.0, 9.0, 0.0)), "{how}");
    }
}

/// $UCSORTHOVIEW and $PUCSORTHOVIEW say the current UCS is an orthographic one (Top, Front...):
/// kept while it still is, 0 once the UCS has changed.
#[test]
fn an_orthographic_ucs_view_is_kept_only_while_it_is_still_true() {
    let (x, y, z) = (Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, 0.0, 1.0));
    let mut d = Drawing::new_metric();
    // Model space in Front (X along X, Y along Z), paper space in Top (the World UCS).
    d.header.set("UCSORG", HVal::Point(Vec3::ZERO));
    d.header.set("UCSXDIR", HVal::Point(x));
    d.header.set("UCSYDIR", HVal::Point(z));
    d.header.set_i64("UCSORTHOVIEW", 3);
    d.header.set_i64("PUCSORTHOVIEW", 1);
    d.header.set("PUCSORG", HVal::Point(Vec3::ZERO));
    for (how, b) in both(&d) {
        assert_eq!(b.header.i64("UCSORTHOVIEW", -1), 3, "{how}: still Front");
        assert_eq!(b.header.i64("PUCSORTHOVIEW", -1), 1, "{how}: still Top");
    }
    // The user rotates both UCSs: neither is orthographic any more.
    let tilted = Vec3::new(1.0, 1.0, 0.0);
    d.header.set("UCSXDIR", HVal::Point(tilted));
    d.header.set("UCSYDIR", HVal::Point(Vec3::new(-1.0, 1.0, 0.0)));
    d.layouts[0].ucs = Some(ucs("", Vec3::ZERO, tilted, Vec3::new(-1.0, 1.0, 0.0)));
    for (how, b) in both(&d) {
        assert_eq!(b.header.i64("UCSORTHOVIEW", -1), 0, "{how}");
        assert_eq!(b.header.i64("PUCSORTHOVIEW", -1), 0, "{how}");
    }
    // Relative to a base UCS: Top of a base turned 90 degrees is that base's own axes.
    d.ucss.push(ucs("BASE", Vec3::ZERO, y, Vec3::new(-1.0, 0.0, 0.0)));
    d.header.set_str("UCSORTHOREF", "BASE");
    d.header.set_i64("UCSORTHOVIEW", 1);
    d.header.set("UCSXDIR", HVal::Point(y));
    d.header.set("UCSYDIR", HVal::Point(Vec3::new(-1.0, 0.0, 0.0)));
    for (how, b) in both(&d) {
        assert_eq!(b.header.i64("UCSORTHOVIEW", -1), 1, "{how}");
        assert_eq!(b.header.str("UCSORTHOREF", ""), "BASE", "{how}: the base goes through DWG as a handle");
    }
    // A hostile view number is not one.
    d.header.set_i64("UCSORTHOVIEW", 99);
    for (how, b) in both(&d) {
        assert_eq!(b.header.i64("UCSORTHOVIEW", -1), 0, "{how}");
    }
}

/// A drawing started in DraftCraft has no paper space UCS in its header: once a layout has a UCS of
/// its own, the header says so too, as AutoCAD reads it for the active layout.
#[test]
fn a_new_drawings_layout_ucs_reaches_the_header() {
    let mut d = Drawing::new_metric();
    assert!(d.header.get("PUCSXDIR").is_none(), "a new drawing has none");
    // Nothing to say while every layout is in the World UCS: nothing is added.
    assert!(!write_dxf(&d).contains("$PUCSXDIR"));
    let turned = ucs("", Vec3::new(2.0, 3.0, 0.0), Vec3::new(0.0, 1.0, 0.0), Vec3::new(-1.0, 0.0, 0.0));
    d.layouts[0].ucs = Some(turned.clone());
    d.active_layout = Some(d.layouts[0].name.clone());
    for (how, b) in both(&d) {
        assert!(near(b.header.get("PUCSORG"), turned.origin), "{how}");
        assert!(near(b.header.get("PUCSXDIR"), turned.x_axis), "{how}");
        assert!(near(b.header.get("PUCSYDIR"), turned.y_axis), "{how}");
    }
}

/// AutoCAD 2000 stops reading a DXF file at a header variable it doesn't know in group 290
/// (`$INTERSECTIONDISPLAY` kept from a 2018 drawing: "Error 50 in drawing header"), so a DXF 2000
/// leaves such variables out; a newer DXF keeps them.
#[test]
fn dxf_2000_leaves_out_the_newer_boolean_variables() {
    use draftcraft_io::{SaveOptions, write_with};
    let mut d = Drawing::new_metric();
    d.header.set_i64("INTERSECTIONDISPLAY", 0);
    d.header.set_i64("CAMERADISPLAY", 1);
    d.header.set_i64("REALWORLDSCALE", 1);
    d.header.set_i64("ISOLINES", 12);
    let old = write_dxf(&d);
    for name in ["$INTERSECTIONDISPLAY", "$CAMERADISPLAY", "$REALWORLDSCALE"] {
        assert!(!old.contains(name), "{name} in DXF 2000");
    }
    assert!(old.contains("$ISOLINES"));
    let opts = SaveOptions { version: Some(draftcraft_io::Version::R2018), ..Default::default() };
    let new = String::from_utf8(write_with(&d, "x.dxf", &opts).unwrap()).unwrap();
    for name in ["$INTERSECTIONDISPLAY", "$CAMERADISPLAY", "$REALWORLDSCALE"] {
        assert!(new.contains(name), "{name} missing from DXF 2018");
    }
}
