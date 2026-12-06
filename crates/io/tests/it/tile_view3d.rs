//! A model viewport's 3D view is kept in its VPORT record: the view direction (16), the target
//! (17), the centre in display coordinates (12), the height (40), the lens (42), the twist (51),
//! perspective (71 bit 1), the render mode (281) and DraftCraft's visual style name (xdata).
//! DXF and DWG save and reopen keep it; a plan view stays a plan view.

use draftcraft_doc::geom::{Vec2, Vec3};
use draftcraft_doc::{Drawing, TileView3d, VisualStyle, VportConfig, VportTile};
use draftcraft_io::{DwgReader, Version, read_dwg_with, read_dxf, write_dwg_own, write_dxf};

fn tile(min: (f64, f64), max: (f64, f64), view3d: Option<TileView3d>) -> VportTile {
    VportTile {
        min: Vec2::new(min.0, min.1),
        max: Vec2::new(max.0, max.1),
        center: Vec2::new(3.0, 4.0),
        height: 20.0,
        aspect: 1.0,
        twist: 0.0,
        view3d,
    }
}

fn iso(style: VisualStyle, perspective: bool) -> TileView3d {
    TileView3d {
        direction: Vec3::new(1.0, -1.0, 1.0) * 30.0,
        target: Vec3::new(5.0, 6.0, 7.0),
        center: Vec2::new(0.5, -0.25),
        height: 42.0,
        twist: 0.3,
        lens: 35.0,
        perspective,
        style,
    }
}

fn tiled() -> Drawing {
    let mut d = Drawing::new_metric();
    let tiles = vec![
        tile((0.0, 0.0), (0.5, 1.0), Some(iso(VisualStyle::Conceptual, true))),
        tile((0.5, 0.0), (1.0, 0.5), None),
        tile((0.5, 0.5), (1.0, 1.0), Some(iso(VisualStyle::XRay, false))),
    ];
    d.vports = vec![VportConfig { name: VportConfig::ACTIVE.into(), tiles: tiles.clone() }, VportConfig { name: "Saved".into(), tiles }];
    d
}

fn same(a: &TileView3d, b: &TileView3d) {
    assert!((a.direction - b.direction).len() < 1e-9, "{a:?} vs {b:?}");
    assert!((a.target - b.target).len() < 1e-9, "{a:?} vs {b:?}");
    assert!((a.center - b.center).len() < 1e-9, "{a:?} vs {b:?}");
    assert!((a.height - b.height).abs() < 1e-9 && (a.lens - b.lens).abs() < 1e-9 && (a.twist - b.twist).abs() < 1e-9, "{a:?} vs {b:?}");
    assert_eq!((a.perspective, a.style), (b.perspective, b.style));
}

fn check(d: &Drawing, back: &Drawing) {
    for cfg in &d.vports {
        let got = back.vports.iter().find(|c| c.name.eq_ignore_ascii_case(&cfg.name)).expect("configuration kept");
        assert_eq!(got.tiles.len(), cfg.tiles.len(), "{}", cfg.name);
        for (a, b) in cfg.tiles.iter().zip(&got.tiles) {
            match (&a.view3d, &b.view3d) {
                (Some(a), Some(b)) => same(a, b),
                (None, None) => {}
                other => panic!("{}: {other:?}", cfg.name),
            }
        }
    }
}

#[test]
fn each_tiles_3d_view_survives_dxf() {
    let d = tiled();
    check(&d, &read_dxf(write_dxf(&d).as_bytes()).expect("reopen"));
}

#[test]
fn each_tiles_3d_view_survives_dwg() {
    let d = tiled();
    let (dwg, _unwritten) = write_dwg_own(&d, Version::R2018).expect("write");
    check(&d, &read_dwg_with(&dwg, DwgReader::Direct).expect("reopen"));
}

#[test]
fn a_lone_3d_view_survives_without_tiles() {
    let mut d = Drawing::new_metric();
    d.vports =
        vec![VportConfig { name: VportConfig::ACTIVE.into(), tiles: vec![tile((0.0, 0.0), (1.0, 1.0), Some(iso(VisualStyle::Hidden, false)))] }];
    let back = read_dxf(write_dxf(&d).as_bytes()).expect("reopen");
    let v = back.vports.iter().find(|c| c.is_active()).and_then(|c| c.tiles.first()).and_then(|t| t.view3d).expect("3D view");
    same(&iso(VisualStyle::Hidden, false), &v);
    // A plan drawing keeps no 3D view.
    let plain = Drawing::new_metric();
    let back = read_dxf(write_dxf(&plain).as_bytes()).expect("reopen");
    assert!(back.vports.iter().flat_map(|c| &c.tiles).all(|t| t.view3d.is_none()), "{:?}", back.vports);
}

/// Another program's VPORT record: a 3D direction, a render mode and no DraftCraft xdata; and
/// hostile values that make no view.
#[test]
fn a_foreign_3d_view_reads_and_hostile_values_do_not() {
    let rec = |name: &str, extra: &[(i32, &str)]| {
        let mut v: Vec<(i32, String)> = vec![(0, "VPORT".into()), (2, name.into()), (70, "0".into())];
        for (c, s) in [(10, "0"), (20, "0"), (11, "1"), (21, "1"), (12, "0"), (22, "0"), (40, "10"), (41, "1.5")] {
            v.push((c, s.into()));
        }
        v.extend(extra.iter().map(|(c, s)| (*c, s.to_string())));
        v
    };
    let mut tags: Vec<(i32, String)> = vec![(0, "SECTION".into()), (2, "TABLES".into()), (0, "TABLE".into()), (2, "VPORT".into())];
    tags.extend(rec("*Active", &[(16, "-1"), (26, "-1"), (36, "1"), (17, "2"), (27, "3"), (37, "4"), (42, "60"), (51, "0"), (71, "0"), (281, "2")]));
    tags.extend(rec("Odd", &[(16, "nan"), (26, "0"), (36, "inf"), (71, "1"), (42, "-5")]));
    tags.extend(rec("Flat", &[(16, "0"), (26, "0"), (36, "1"), (281, "4")]));
    tags.extend([(0, "ENDTAB".into()), (0, "ENDSEC".into()), (0, "EOF".into())]);
    let dxf: String = tags.iter().map(|(c, v)| format!("{c}\n{v}\n")).collect();
    let d = read_dxf(dxf.as_bytes()).expect("read");
    let first = |n: &str| d.vports.iter().find(|c| c.name.eq_ignore_ascii_case(n)).and_then(|c| c.tiles.first()).copied();
    let a = first("*Active").expect("*Active");
    let v = a.view3d.expect("a 3D view");
    assert_eq!((v.style, v.perspective), (VisualStyle::Hidden, false));
    assert!((v.direction - Vec3::new(-1.0, -1.0, 1.0)).len() < 1e-12 && (v.target - Vec3::new(2.0, 3.0, 4.0)).len() < 1e-12, "{v:?}");
    assert!((v.lens - 60.0).abs() < 1e-12);
    // The plan view of a 3D tile looks down on its target.
    assert!((a.center - Vec2::new(2.0, 3.0)).len() < 1e-12, "{a:?}");
    // A direction that is no direction, in perspective: looking down Z, with the standard lens.
    let odd = first("Odd").and_then(|t| t.view3d).unwrap_or_else(|| panic!("perspective is 3D: {:?}", d.vports));
    assert!(odd.usable() && odd.perspective && odd.direction == Vec3::Z && odd.lens == 50.0, "{odd:?}");
    // Looking down Z in parallel is the plan view, whatever the render mode.
    assert_eq!(first("Flat").map(|t| t.view3d), Some(None));
    // And all of it writes again.
    let again = read_dxf(write_dxf(&d).as_bytes()).expect("reopen");
    check(&d, &again);
}
