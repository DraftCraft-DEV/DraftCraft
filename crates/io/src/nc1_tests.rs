//! NC1 tests. The parts are made up in the shape the DSTV standard describes, not copied from any
//! file.

use super::*;

fn head(code: &str, profile: &str, dims: [f64; 6]) -> String {
    let [l, h, b, tf, tw, r] = dims;
    format!("ST\n o\n d\n p\n m1\n S355\n 1\n {profile}\n {code}\n {l}\n {h}\n {b}\n {tf}\n {tw}\n {r}\n")
}

fn plate_text() -> String {
    format!(
        "{}BO\n v 50.0 50.0 20.0\nAK\n v 0 0\n v 200 0\n v 200 100\n v 0 100\n v 0 0\nEN\n",
        head("B", "PL10", [200.0, 100.0, 10.0, 10.0, 10.0, 0.0])
    )
}

#[test]
fn nc1_files_are_told_from_other_nc_files() {
    assert!(is_nc1("a.nc1", b""));
    assert!(is_nc1("a.NC", b"ST\n x\n"));
    assert!(!is_nc1("a.nc", b"G21\nG0 X0\n"));
    assert!(!is_nc1("a.dxf", b"ST\n"));
}

#[test]
fn a_plate_opens_by_its_name() {
    let d = crate::read(plate_text().as_bytes(), "p.nc1").expect("opens");
    assert_eq!(d.header.i64("INSUNITS", 0), 4);
    assert!(d.read_notes.iter().any(|n| n.contains("plate m1")), "{:?}", d.read_notes);
    let kinds: Vec<&str> = d.model.iter().map(|e| e.kind.type_name()).collect();
    if cfg!(feature = "solids") {
        assert_eq!(kinds, ["3D Solid"]);
    } else {
        assert!(kinds.contains(&"Polyline") || kinds.contains(&"LWPolyline"), "{kinds:?}");
        assert_eq!(d.model.iter().filter(|e| matches!(e.kind, EntityKind::Circle(_))).count(), 1);
    }
}

#[test]
fn the_faces_drawn_flat_are_the_plate_and_its_holes() {
    let part = read_nc1_bytes(plate_text().as_bytes()).expect("reads");
    let m = member(&part, None, None).expect("a plate");
    let mut d = Drawing::new_metric();
    draw_flat(&mut d, &m);
    assert_eq!(d.model.iter().filter(|e| matches!(e.kind, EntityKind::LwPolyline(_))).count(), 1);
    assert_eq!(d.model.iter().filter(|e| matches!(e.kind, EntityKind::Circle(_))).count(), 1);
}

#[test]
fn hostile_nc1_files_are_errors_not_crashes() {
    for text in
        ["", "ST\n", "ST\n a\nEN\n", "ST\n\n\n\n\n\n\n\n I\n 1e308\n 1e308\n 1e308\n 1e308\n 1e308\n 1e308\n", "\u{0}\u{1}ST\nBO\n v nan nan nan\n"]
    {
        let _ = crate::read(text.as_bytes(), "x.nc1");
    }
    // Another program's file with the same extension: refused with one "NC1:" in the reason.
    let e = crate::read(b"VERSION 4.0 OTHER SAVE FILE\r\n1,2,3\r\n", "x.nc1").expect_err("not DSTV").to_string();
    assert_eq!(e.matches("NC1:").count(), 1, "{e}");
    let huge = format!("{}BO\n{}EN\n", head("B", "PL", [100.0, 100.0, 5.0, 5.0, 5.0, 0.0]), " v 50 50 1e300\n".repeat(1000));
    let _ = crate::read(huge.as_bytes(), "x.nc1");
}

#[cfg(feature = "solids")]
#[test]
fn rolled_profiles_open_as_solids_of_the_right_volume() {
    let vol = |text: String| {
        let part = read_nc1_bytes(text.as_bytes()).expect("reads");
        let m = member(&part, None, None).expect("a member");
        let b = solid::member_body(&m).expect("a solid");
        b.mass().expect("mass").volume
    };
    // A beam: web over the full height, two flanges, the web's overlap with them counted once.
    let (l, h, b, tf, tw) = (1000.0, 300.0, 150.0, 10.0, 6.0);
    let beam = vol(format!("{}EN\n", head("I", "W", [l, h, b, tf, tw, 0.0])));
    let want = l * (h * tw + 2.0 * b * tf - 2.0 * tw * tf);
    assert!((beam - want).abs() < want * 1e-6, "{beam} vs {want}");
    // With a 22 hole through the web and an 18 hole through the top flange.
    let holed = vol(format!("{}BO\n v 100.0 150.0 22.0\n o 200.0 40.0 18.0\nEN\n", head("I", "W", [l, h, b, tf, tw, 0.0])));
    let cut = std::f64::consts::PI / 4.0 * (22.0 * 22.0 * tw + 18.0 * 18.0 * tf);
    assert!((holed - (want - cut)).abs() < want * 1e-6, "{holed} vs {}", want - cut);
    // An angle: two legs sharing the heel.
    let (h, t) = (100.0, 10.0);
    let angle = vol(format!("{}EN\n", head("L", "L", [l, h, h, t, t, 0.0])));
    let want = l * (2.0 * h * t - t * t);
    assert!((angle - want).abs() < want * 1e-6, "{angle} vs {want}");
    // A square tube: four walls, each corner counted once.
    let tube = vol(format!("{}EN\n", head("M", "HSS", [l, h, h, t, t, 0.0])));
    let want = l * (h * h - (h - 2.0 * t) * (h - 2.0 * t));
    assert!((tube - want).abs() < want * 1e-6, "{tube} vs {want}");
    // A round tube.
    let ro = vol(format!("{}EN\n", head("RO", "PIPE", [l, 100.0, 100.0, 5.0, 5.0, 0.0])));
    let want = std::f64::consts::PI / 4.0 * (100.0f64.powi(2) - 90.0f64.powi(2)) * l;
    assert!((ro - want).abs() < want * 1e-4, "{ro} vs {want}");
}

/// Two holes drilled a little apart, their circles overlapping (as a real file does): both are
/// cut, and the solid is built rather than drawn flat.
#[cfg(feature = "solids")]
#[test]
fn overlapping_holes_are_both_cut() {
    let (l, h, b, tf, tw) = (400.0, 350.0, 127.0, 8.0, 6.0);
    let text = format!("{}BO\n v 38.1 196.85 20.64\n v 38.1 196.90 20.64\n v 300.0 100.0 20.64\nEN\n", head("I", "W", [l, h, b, tf, tw, 0.0]));
    let part = read_nc1_bytes(text.as_bytes()).expect("reads");
    let m = member(&part, None, None).expect("a member");
    let v = solid::member_body(&m).expect("a solid").mass().expect("mass").volume;
    let full = l * (h * tw + 2.0 * b * tf - 2.0 * tw * tf);
    let one = std::f64::consts::PI / 4.0 * 20.64 * 20.64 * tw;
    // Two holes' worth and a sliver: the two overlapping ones are a little more than one.
    assert!(v < full - 2.0 * one && v > full - 2.2 * one, "{v} vs {}", full - 2.0 * one);
}

#[test]
fn an_opened_part_saves_back_as_it_was_read() {
    for text in [plate_text(), plate_text().replace('\n', "\r\n"), plate_text().trim_end().to_string()] {
        let d = crate::read(text.as_bytes(), "p.nc1").expect("opens");
        assert_eq!(kept_part(&d).as_deref(), Some(text.as_bytes()));
        assert_eq!(crate::write(&d, "out.nc1").expect("saves"), text.as_bytes());
    }
}

#[test]
fn the_part_travels_with_the_drawing_in_dwg_and_dxf() {
    let text = plate_text();
    let d = crate::read(text.as_bytes(), "p.nc1").expect("opens");
    for name in ["p.dxf", "p.dwg"] {
        let bytes = crate::write(&d, name).expect("writes");
        let back = crate::read(&bytes, name).expect("reads");
        assert_eq!(kept_part(&back).as_deref(), Some(text.as_bytes()), "{name}");
        assert_eq!(crate::write(&back, "p.nc1").map_err(|e| e.to_string()), Ok(text.clone().into_bytes()), "{name}");
    }
}

#[test]
fn an_edited_part_or_a_drawing_without_one_is_not_saved_as_nc1() {
    let mut d = crate::read(plate_text().as_bytes(), "p.nc1").expect("opens");
    let h = d.new_handle();
    d.model.push(Entity::new(h, EntityKind::Circle(draftcraft_doc::Circle { center: Vec3::new(1.0, 1.0, 0.0), radius: 1.0 })));
    let e = crate::write(&d, "p.nc1").expect_err("edited");
    assert!(e.to_string().contains("edited"), "{e}");
    let e = crate::write(&Drawing::new_metric(), "p.nc1").expect_err("no part");
    assert!(e.to_string().contains("NC1OUT"), "{e}");
}

#[test]
fn a_part_too_long_to_keep_opens_with_a_note() {
    let mut text = plate_text().replace("EN\n", "");
    while text.len() <= MAX_KEPT {
        text.push_str("** a comment line that makes the file longer\n");
    }
    text.push_str("EN\n");
    let d = crate::read(text.as_bytes(), "p.nc1").expect("opens");
    assert!(kept_part(&d).is_none());
    assert!(d.read_notes.iter().any(|n| n.contains("too long")), "{:?}", d.read_notes);
}

#[test]
fn damaged_kept_part_data_does_not_panic() {
    let t = |code: i32, v: &str| RawTag { code, value: v.to_string() };
    let cases: Vec<Vec<RawTag>> = vec![
        vec![t(1001, APP)],
        vec![t(1001, APP), t(1000, "NC1 9")],
        vec![t(1001, APP), t(1000, KEPT_FORM), t(1070, "x")],
        vec![t(1001, APP), t(1000, KEPT_FORM), t(1070, "1"), t(1070, "1"), t(1000, "not an nc1 file")],
        vec![t(1001, "OTHER"), t(1001, APP), t(1000, KEPT_FORM), t(1070, "0"), t(1070, "0")],
    ];
    for xdata in cases {
        let mut d = Drawing::new_metric();
        let mut e = Entity::new(d.new_handle(), EntityKind::Circle(draftcraft_doc::Circle { center: Vec3::new(0.0, 0.0, 0.0), radius: 1.0 }));
        e.common.xdata = xdata;
        d.model.push(e);
        let _ = kept_part(&d);
        assert!(crate::write(&d, "p.nc1").is_err());
    }
}
