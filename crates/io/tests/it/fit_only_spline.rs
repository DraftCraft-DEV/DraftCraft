//! A SPLINE stored with fit points only is rebuilt as AutoCAD builds it, and a conic arc (a
//! rational spline) keeps its exact data through DXF and DWG.

use draftcraft_doc::{Common, Drawing, EntityKind, Space};
use draftcraft_geom::{FitOptions, Spline, Vec2};

const FIT: [(f64, f64); 4] = [(760.0, 160.0), (770.0, 175.0), (785.0, 165.0), (795.0, 180.0)];

/// The SPLINE a DXF 2018 file from another program holds: four fit points, degree 3, no
/// tangents, no knots and no control points.
fn fit_only_dxf() -> String {
    let mut s = String::from(
        "0\r\nSECTION\r\n2\r\nENTITIES\r\n0\r\nSPLINE\r\n8\r\n0\r\n100\r\nAcDbSpline\r\n70\r\n8\r\n71\r\n3\r\n72\r\n0\r\n73\r\n0\r\n74\r\n4\r\n",
    );
    for (x, y) in FIT {
        s += &format!("11\r\n{x:?}\r\n21\r\n{y:?}\r\n31\r\n0.0\r\n");
    }
    s + "0\r\nENDSEC\r\n0\r\nEOF\r\n"
}

fn splines(d: &Drawing) -> Vec<Spline> {
    d.model.iter().filter_map(|e| if let EntityKind::Spline(s) = &e.kind { Some(s.clone()) } else { None }).collect()
}

fn only_spline(d: &Drawing) -> Spline {
    let got = splines(d);
    assert_eq!(got.len(), 1);
    got.into_iter().next().unwrap()
}

/// The cubic AutoCAD builds through the four points: chord-length knots, free ends (no
/// curvature there) and two control points more than fit points. The chords are equal here, so
/// the control points are exact thirds and ninths.
fn autocads_control_points() -> [Vec2; 6] {
    [
        Vec2::new(760.0, 160.0),
        Vec2::new(760.0 + 25.0 / 9.0, 160.0 + 70.0 / 9.0),
        Vec2::new(768.0 + 1.0 / 3.0, 183.0 + 1.0 / 3.0),
        Vec2::new(786.0 + 2.0 / 3.0, 156.0 + 2.0 / 3.0),
        Vec2::new(792.0 + 2.0 / 9.0, 172.0 + 2.0 / 9.0),
        Vec2::new(795.0, 180.0),
    ]
}

/// The curve passes through every fit point (at its chord-length parameter) and has AutoCAD's
/// control points.
fn check_autocads_curve(sp: &Spline, what: &str) {
    let fit: Vec<Vec2> = FIT.iter().map(|(x, y)| Vec2::new(*x, *y)).collect();
    assert_eq!(sp.fit, fit, "{what}: fit points kept");
    assert_eq!((sp.degree, sp.control.len()), (3, fit.len() + 2), "{what}: n + 2 control points");
    for (got, want) in sp.control.iter().zip(autocads_control_points()) {
        assert!(got.near(want, 1e-9), "{what}: {got:?} vs AutoCAD's {want:?}");
    }
    let (lo, _) = sp.domain();
    let mut t = lo;
    for (i, q) in fit.iter().enumerate() {
        if i > 0 {
            t += fit[i - 1].dist(*q);
        }
        assert!(sp.eval(t).dist(*q) <= 1e-9, "{what}: fit point {i} missed by {}", sp.eval(t).dist(*q));
    }
}

#[test]
fn a_fit_only_spline_is_rebuilt_through_its_fit_points_as_autocad_builds_it() {
    let d = draftcraft_io::read(fit_only_dxf().as_bytes(), "fit.dxf").unwrap();
    let sp = only_spline(&d);
    check_autocads_curve(&sp, "read");

    // Saved and opened again three times, as DXF and as DWG at every version: the same curve.
    let mut dxf = d.clone();
    for pass in 1..=3 {
        dxf = draftcraft_io::read(&draftcraft_io::write(&dxf, "a.dxf").unwrap(), "a.dxf").unwrap();
        check_autocads_curve(&only_spline(&dxf), &format!("dxf pass {pass}"));
    }
    #[cfg(not(target_arch = "wasm32"))]
    for v in draftcraft_io::Version::ALL {
        let opts = draftcraft_io::SaveOptions { version: Some(v), binary: false };
        let mut dwg = d.clone();
        for pass in 1..=3 {
            dwg = draftcraft_io::read(&draftcraft_io::write_with(&dwg, "a.dwg", &opts).unwrap(), "a.dwg").unwrap();
            check_autocads_curve(&only_spline(&dwg), &format!("dwg {v} pass {pass}"));
        }
    }
}

/// SPLINE through the same points builds the curve a file's fit points rebuild, so a spline
/// drawn here keeps its shape when DWG stores it by its fit points.
#[test]
fn a_spline_drawn_through_points_is_the_one_its_fit_points_rebuild() {
    let fit: Vec<Vec2> = FIT.iter().map(|(x, y)| Vec2::new(*x, *y)).collect();
    let drawn = Spline::fit_with(&fit, false, FitOptions::default());
    check_autocads_curve(&drawn, "drawn");
    let mut d = Drawing::new_metric();
    d.add(&Space::Model, Common::default(), EntityKind::Spline(drawn.clone())).unwrap();
    #[cfg(not(target_arch = "wasm32"))]
    for v in draftcraft_io::Version::ALL {
        let opts = draftcraft_io::SaveOptions { version: Some(v), binary: false };
        let back = only_spline(&draftcraft_io::read(&draftcraft_io::write_with(&d, "a.dwg", &opts).unwrap(), "a.dwg").unwrap());
        assert!(back.control.iter().zip(&drawn.control).all(|(a, b)| a.near(*b, 1e-9)), "dwg {v}");
        assert_eq!(back.knots.len(), drawn.knots.len(), "dwg {v}");
    }
}

/// A conic arc's data, bit for bit.
fn bits(s: &Spline) -> (usize, bool, Vec<u64>, Vec<u64>, Vec<u64>, usize, Option<u64>) {
    let b = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
    let pts: Vec<f64> = s.control.iter().flat_map(|p| [p.x, p.y]).collect();
    (s.degree, s.closed, b(&s.knots), b(&pts), b(&s.weights), s.fit.len(), s.conic_rho().map(f64::to_bits))
}

/// CONIC arcs (rational quadratic splines, Rho in Properties) are stored by their control
/// points, weights and knots, never by fit points: DXF and DWG at every version give them back
/// bit for bit, three saves in a row, Rho included.
#[test]
fn conic_arcs_keep_their_weights_points_knots_and_rho_bit_for_bit() {
    let (start, apex, end) = (Vec2::new(0.1, -0.3), Vec2::new(5.7, 5.3), Vec2::new(10.9, 0.2));
    let mut d = Drawing::new_metric();
    let mut want = Vec::new();
    for rho in [0.05, 0.2, 1.0 / 3.0, 0.5, 0.7, 0.8, 0.97] {
        let c = Spline::conic(start, apex, end, rho).unwrap();
        want.push(bits(&c));
        d.add(&Space::Model, Common::default(), EntityKind::Spline(c)).unwrap();
    }
    // A conic with end weights other than 1 (as another program may store one) and the rho
    // Properties set on one.
    let c = Spline::conic(start, apex, end, 0.4).unwrap();
    let uneven = Spline { weights: vec![2.5, c.weights[1] * 1.75, 1.225], ..c.clone() };
    let reshaped = uneven.with_conic_rho(0.62).unwrap();
    for s in [uneven, reshaped] {
        want.push(bits(&s));
        d.add(&Space::Model, Common::default(), EntityKind::Spline(s)).unwrap();
    }
    assert!(want.iter().all(|w| w.6.is_some()), "all conics");
    let check = |back: &Drawing, what: &str| {
        let got: Vec<_> = splines(back).iter().map(bits).collect();
        assert_eq!(got, want, "{what}");
    };
    let mut dxf = d.clone();
    for pass in 1..=3 {
        dxf = draftcraft_io::read(&draftcraft_io::write(&dxf, "c.dxf").unwrap(), "c.dxf").unwrap();
        check(&dxf, &format!("dxf pass {pass}"));
    }
    #[cfg(not(target_arch = "wasm32"))]
    for v in draftcraft_io::Version::ALL {
        let opts = draftcraft_io::SaveOptions { version: Some(v), binary: false };
        let mut dwg = d.clone();
        for pass in 1..=3 {
            dwg = draftcraft_io::read(&draftcraft_io::write_with(&dwg, "c.dwg", &opts).unwrap(), "c.dwg").unwrap();
            check(&dwg, &format!("dwg {v} pass {pass}"));
        }
        // And binary DXF.
        let opts = draftcraft_io::SaveOptions { version: Some(v), binary: true };
        if let Ok(bytes) = draftcraft_io::write_with(&d, "c.dxf", &opts) {
            check(&draftcraft_io::read(&bytes, "c.dxf").unwrap(), &format!("binary dxf {v}"));
        }
    }
}
