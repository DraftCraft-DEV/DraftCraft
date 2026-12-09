//! Circles, arcs, polylines, solids and block references in a plane other than XY keep that
//! plane when the drawing is saved as DXF or DWG: the writer puts their points back in the
//! entity's OCS and writes the extrusion (210), the inverse of what the reader does. They used
//! to be written without it, which laid a side-view polyline flat in the XY plane.

use draftcraft_doc::{Drawing, EntityKind};
use draftcraft_geom::Vec3;

/// One entity's DXF groups with a given extrusion.
fn ent(kind: &str, groups: &str, n: (f64, f64, f64)) -> String {
    format!("0\n{kind}\n8\n0\n{groups}210\n{}\n220\n{}\n230\n{}\n", n.0, n.1, n.2)
}

fn source() -> String {
    let mut s = String::from(
        "0\nSECTION\n2\nBLOCKS\n0\nBLOCK\n2\nB\n70\n0\n10\n0\n20\n0\n30\n0\n0\nLINE\n8\n0\n10\n0\n20\n0\n30\n0\n11\n1\n21\n0\n31\n0\n0\nENDBLK\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n",
    );
    for n in [(-1.0, 0.0, 0.0), (0.6, 0.0, 0.8), (0.0, 0.0, -1.0), (0.0, 0.48, -0.877_496_438_739_212_2)] {
        s += &ent("CIRCLE", "10\n3\n20\n4\n30\n5\n40\n2\n", n);
        s += &ent("ARC", "10\n3\n20\n4\n30\n5\n40\n2\n100\nAcDbArc\n50\n10\n51\n80\n", n);
        s += &ent("LWPOLYLINE", "90\n3\n70\n0\n38\n1.5\n10\n1\n20\n2\n42\n0.5\n10\n4\n20\n2\n10\n4\n20\n6\n", n);
        s += &ent("SOLID", "10\n0\n20\n0\n30\n2\n11\n1\n21\n0\n31\n2\n12\n0\n22\n1\n32\n2\n13\n1\n23\n1\n33\n2\n", n);
        s += &ent("INSERT", "2\nB\n10\n7\n20\n8\n30\n9\n41\n2\n42\n3\n43\n1\n50\n30\n", n);
    }
    s + "0\nENDSEC\n0\nEOF\n"
}

fn close(a: Vec3, b: Vec3) -> bool {
    (a - b).len() < 1e-9
}

/// Every entity as read compares with its counterpart after the round trip.
fn same(a: &Drawing, b: &Drawing, how: &str) {
    let (ea, eb): (Vec<_>, Vec<_>) = (a.model.iter().collect(), b.model.iter().collect());
    assert_eq!(ea.len(), eb.len(), "{how}: entity count");
    assert_eq!(ea.len(), 20, "{how}: the source has 20 entities");
    for (x, y) in ea.iter().zip(eb.iter()) {
        assert!(
            close(x.common.extrusion.normalized(), y.common.extrusion.normalized()),
            "{how}: extrusion of {:?} became {:?}",
            x.kind,
            y.common.extrusion
        );
        let ok = match (&x.kind, &y.kind) {
            (EntityKind::Circle(p), EntityKind::Circle(q)) => close(p.center, q.center) && (p.radius - q.radius).abs() < 1e-9,
            (EntityKind::Arc(p), EntityKind::Arc(q)) => close(p.center, q.center) && (p.start - q.start).abs() < 1e-9 && (p.end - q.end).abs() < 1e-9,
            (EntityKind::LwPolyline(p), EntityKind::LwPolyline(q)) => {
                (p.elevation - q.elevation).abs() < 1e-9
                    && p.vertices.len() == q.vertices.len()
                    && p.vertices.iter().zip(&q.vertices).all(|(v, w)| (v.p - w.p).len() < 1e-9 && (v.bulge - w.bulge).abs() < 1e-9)
            }
            (EntityKind::Solid(p), EntityKind::Solid(q)) => p.corners.iter().zip(q.corners).all(|(c, d)| close(*c, d)),
            (EntityKind::Insert(p), EntityKind::Insert(q)) => {
                close(p.insert, q.insert) && close(p.scale, q.scale) && (p.rotation - q.rotation).abs() < 1e-9
            }
            _ => false,
        };
        assert!(ok, "{how}: {:?} became {:?}", x.kind, y.kind);
    }
}

#[test]
fn tilted_entities_keep_their_plane_in_dxf_and_dwg() {
    let d = draftcraft_io::read_dxf(source().as_bytes()).unwrap();
    let dxf = draftcraft_io::write_dxf(&d);
    same(&d, &draftcraft_io::read_dxf(dxf.as_bytes()).unwrap(), "DXF");
    let dwg = draftcraft_io::write(&d, "x.dwg").unwrap();
    same(&d, &draftcraft_io::read(&dwg, "x.dwg").unwrap(), "DWG");
}

#[test]
fn a_side_view_circle_is_written_in_its_ocs_with_its_extrusion() {
    // Centre (3,4,5) in the OCS of (-1,0,0): the reader puts it at world (-5,-3,4).
    let d = draftcraft_io::read_dxf(source().as_bytes()).unwrap();
    let EntityKind::Circle(c) = &d.model.iter().next().unwrap().kind else { panic!("a circle") };
    assert!(close(c.center, Vec3::new(-5.0, -3.0, 4.0)), "read at {:?}", c.center);
    let dxf = draftcraft_io::write_dxf(&d);
    let lines: Vec<&str> = dxf.lines().map(str::trim).collect();
    let at = lines.windows(2).position(|w| w == ["0", "CIRCLE"]).unwrap();
    let rec: Vec<&str> = lines[at..].iter().take_while(|l| **l != "ENDSEC").copied().collect();
    let group = |code: &str| rec.chunks(2).skip(1).find(|p| p[0] == code).map(|p| p[1].parse::<f64>().unwrap());
    assert_eq!((group("10"), group("20"), group("30")), (Some(3.0), Some(4.0), Some(5.0)));
    assert_eq!((group("210"), group("220"), group("230")), (Some(-1.0), Some(0.0), Some(0.0)));
}
