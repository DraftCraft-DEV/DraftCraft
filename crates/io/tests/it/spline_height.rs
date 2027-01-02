//! A spline's height is saved and read back in DXF and in every DWG version (#237).

use draftcraft_doc::{Common, Drawing, EntityKind, Space};
use draftcraft_geom::{FitOptions, Spline, Vec2};
use draftcraft_io::Version;

fn splines() -> Vec<Spline> {
    let pts = [Vec2::new(0.0, 0.0), Vec2::new(4.0, 3.0), Vec2::new(8.0, -1.0), Vec2::new(12.0, 2.0)];
    vec![
        Spline { elevation: 7.5, ..Spline::fit_with(&pts, false, FitOptions::default()) },
        Spline { elevation: -3.0, ..Spline::fit_with(&pts, true, FitOptions::default()) },
        Spline { elevation: 1e3, ..Spline::from_control(pts.to_vec(), 3) },
        Spline { elevation: 2.0, ..Spline::conic(pts[0], pts[1], pts[2], 0.6).unwrap() },
        Spline::from_control(pts.to_vec(), 2),
    ]
}

fn heights(d: &Drawing) -> Vec<f64> {
    d.space(&Space::Model).unwrap().iter().filter_map(|e| if let EntityKind::Spline(s) = &e.kind { Some(s.elevation) } else { None }).collect()
}

#[test]
fn a_splines_height_is_saved() {
    let mut d = Drawing::new_metric();
    for s in splines() {
        d.add(&Space::Model, Common::default(), EntityKind::Spline(s)).unwrap();
    }
    let want = heights(&d);
    assert_eq!(want, [7.5, -3.0, 1e3, 2.0, 0.0]);
    let back = draftcraft_io::read(&draftcraft_io::write(&d, "a.dxf").unwrap(), "a.dxf").unwrap();
    assert_eq!(heights(&back), want, "DXF");
    for v in [Version::R2000, Version::R2004, Version::R2007, Version::R2010, Version::R2013, Version::R2018] {
        let (bytes, _) = draftcraft_io::write_dwg_own(&d, v).unwrap();
        let back = draftcraft_io::read(&bytes, "a.dwg").unwrap();
        assert_eq!(heights(&back), want, "{v:?}");
    }
}
