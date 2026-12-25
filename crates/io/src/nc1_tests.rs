//! NC1 tests. The parts are made up in the shape the DSTV standard describes, not copied from any
//! file.

use super::*;
use draftcraft_doc::parts::{ETCH, Found, INSIDE, OUTSIDE, PUNCH, TEXT};
use draftcraft_geom::Vec3;

/// The one part a drawing holds: its reference and its definition.
fn the_part(d: &Drawing) -> (Entity, Block) {
    let (e, b) = parts::single_part(d).expect("one part");
    (e.clone(), Block::clone(b))
}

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
fn a_plate_opens_as_a_part() {
    let d = crate::read(plate_text().as_bytes(), "p.nc1").expect("opens");
    assert_eq!(d.header.i64("INSUNITS", 0), 4);
    assert!(d.read_notes.iter().any(|n| n.contains("plate m1")), "{:?}", d.read_notes);
    let (e, b) = the_part(&d);
    assert_eq!((b.name.as_str(), b.units, parts::mark_of(&e).as_deref(), parts::quantity_of(&e)), ("m1", 4, Some("m1"), 1));
    let kinds: Vec<(&str, &str)> = b.entities.iter().map(|e| (e.common.layer.as_str(), e.kind.type_name())).collect();
    assert_eq!(kinds.len(), 2, "{kinds:?}");
    assert_eq!((kinds[0].0, kinds[1]), (OUTSIDE, (INSIDE, "Circle")));
    let Some(Found::Read(p)) = parts::part_of(&b) else { panic!("a part") };
    assert_eq!((p.grade.as_str(), p.thickness, p.profile.as_str(), p.code.as_str()), ("S355", Some(10.0), "PL10", "B"));
}

#[test]
fn a_part_without_a_mark_is_named_after_its_file() {
    let text = plate_text().replace("\n m1\n", "\n\n");
    let d = crate::read(text.as_bytes(), "bracket 7.nc1").expect("opens");
    assert_eq!(the_part(&d).1.name, "bracket 7");
    assert_eq!(crate::write(&d, "out.nc1").expect("saves"), text.as_bytes());
}

#[test]
fn a_flat_part_has_each_kind_of_path_on_its_own_layer() {
    let text = plate_text().replace(
        "EN\n",
        "IK\n v 100 20\n v 140 20\n v 140 40\n v 100 20\nKO\n v 10s 10 0\n v 90s 10 0\nPU\n v 20s 80 0\nSI\n v 30u 70 0 8 P104\nEN\n",
    );
    let d = crate::read(text.as_bytes(), "p.nc1").expect("opens");
    let (_, b) = the_part(&d);
    let got: Vec<(&str, &str)> = b.entities.iter().map(|e| (e.common.layer.as_str(), e.kind.type_name())).collect();
    let on = |layer: &str| got.iter().filter(|(l, _)| *l == layer).count();
    assert_eq!((on(OUTSIDE), on(INSIDE), on(ETCH), on(PUNCH), on(TEXT)), (1, 2, 1, 1, 1), "{got:?}");
    assert_eq!(got.len(), 6, "{got:?}");
    for layer in [OUTSIDE, INSIDE, ETCH, PUNCH, TEXT] {
        assert!(d.layer(layer).is_some(), "{layer}");
    }
    // Saved back as it was read, also after a round trip.
    assert_eq!(write(&d).expect("writes"), text.as_bytes());
    for name in ["a.dxf", "a.dwg"] {
        let bytes = crate::write(&d, name).expect("saves");
        let back = crate::read(&bytes, name).expect("reads");
        assert_eq!(write(&back).expect(name), text.as_bytes());
    }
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
    let beam = format!("{}BO\n v 100.0 150.0 22.0\nEN\n", head("I", "W", [1000.0, 300.0, 150.0, 10.0, 6.0, 0.0]));
    let long = format!("{}{}EN\n", plate_text().replace("EN\n", ""), "** a comment line that makes the file longer\n".repeat(2000));
    for text in [plate_text(), plate_text().replace('\n', "\r\n"), plate_text().trim_end().to_string(), beam, long] {
        let d = crate::read(text.as_bytes(), "p.nc1").expect("opens");
        assert_eq!(crate::write(&d, "out.nc1").expect("saves"), text.as_bytes());
        // It travels with the drawing.
        for name in ["p.dxf", "p.dwg"] {
            let back = crate::read(&crate::write(&d, name).expect("writes"), name).expect("reads");
            assert_eq!(parts::part_of(&the_part(&back).1), parts::part_of(&the_part(&d).1), "{name}");
            assert_eq!(crate::write(&back, "p.nc1").map_err(|e| e.to_string()), Ok(text.clone().into_bytes()), "{name}");
        }
    }
}

#[test]
fn a_part_kept_by_draftcraft_3_5_is_still_written_back() {
    let text = plate_text();
    let file = read_nc1_bytes(text.as_bytes()).expect("reads");
    let (m, mk) = (member(&file, None, None).expect("a plate"), marks(&file));
    let mut fresh = Drawing::new_metric();
    for objects in [objects(&mut fresh, &m, &mk), parts::flat_objects(&m, &mk)] {
        let mut d = Drawing::new_metric();
        d.model = store(&mut d, objects);
        let first = d.model.iter().next().expect("an object").handle;
        d.model.modify(first, |e| e.common.xdata = keep_tags(&text));
        assert_eq!(kept_part(&d).as_deref(), Some(text.as_bytes()));
        for name in ["p.dxf", "p.dwg"] {
            let back = crate::read(&crate::write(&d, name).expect("writes"), name).expect("reads");
            assert_eq!(crate::write(&back, "p.nc1").map_err(|e| e.to_string()), Ok(text.clone().into_bytes()), "{name}");
        }
        // Not once it was edited.
        let h = d.new_handle();
        d.model.push(Entity::new(h, EntityKind::Circle(draftcraft_doc::Circle { center: Vec3::new(1.0, 1.0, 0.0), radius: 1.0 })));
        let e = crate::write(&d, "p.nc1").expect_err("edited");
        assert!(e.to_string().contains("edited"), "{e}");
    }
}

#[test]
fn only_a_drawing_that_is_one_part_is_saved_as_nc1() {
    let mut d = crate::read(plate_text().as_bytes(), "p.nc1").expect("opens");
    let h = d.new_handle();
    d.model.push(Entity::new(h, EntityKind::Circle(draftcraft_doc::Circle { center: Vec3::new(1.0, 1.0, 0.0), radius: 1.0 })));
    for d in [d, Drawing::new_metric()] {
        let e = crate::write(&d, "p.nc1").expect_err("not one part");
        assert!(e.to_string().contains("NC1OUT"), "{e}");
    }
}

/// A solid changed by any program is told from the one the file made.
#[cfg(feature = "solids")]
#[test]
fn a_changed_profile_is_not_written_as_its_old_file() {
    let text = format!("{}EN\n", head("I", "W", [1000.0, 300.0, 150.0, 10.0, 6.0, 0.0]));
    let mut d = crate::read(text.as_bytes(), "p.nc1").expect("opens");
    let (_, mut b) = the_part(&d);
    let h = b.entities.iter().next().expect("a solid").handle;
    b.entities.modify(h, |e| {
        if let EntityKind::Solid3d(so) = &mut e.kind {
            so.volume *= 0.9;
        }
    });
    d.blocks.insert(b.name.clone(), std::sync::Arc::new(b));
    let e = crate::write(&d, "p.nc1").expect_err("changed").to_string();
    assert!(e.contains("only plates"), "{e}");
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
