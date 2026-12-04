// Copyright (c) 2026 DraftCraft Engineering Ventures {D.E.V.} and contributors.
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Member tests. The parts are made up in the shape the standard describes, not copied from any
//! file.

use super::*;
use crate::nc1::read_nc1;

fn head(code: &str, profile: &str, dims: [f64; 6]) -> String {
    let [l, h, b, tf, tw, r] = dims;
    format!("ST\n o\n d\n p\n m1\n S355\n 1\n {profile}\n {code}\n {l}\n {h}\n {b}\n {tf}\n {tw}\n {r}\n")
}

#[test]
fn a_beam_is_its_web_and_two_flanges_in_place() {
    // A 1000 long beam, 300 deep, 150 wide, flanges 10, web 6; a hole in the web and one in the
    // top flange; a cope on the web's top end.
    let text = format!(
        "{}BO\n v 100.0 150.0 22.0\n o 200.0 40.0 18.0\nAK\n v 0 0\n v 1000 0\n v 1000 300\n v 80 300\n v 80 250\n v 0 250\nEN\n",
        head("I", "W12X26", [1000.0, 300.0, 150.0, 10.0, 6.0, 12.0])
    );
    let m = member(&read_nc1(&text).expect("reads"), None, None).expect("a member");
    assert_eq!(m.section, Section::I);
    assert_eq!(m.faces.len(), 3);
    let web = m.faces.iter().find(|f| f.face == Nc1Face::Front).expect("the web");
    assert_eq!(web.plate.holes.len(), 1);
    assert!((web.plate.thickness - 6.0).abs() < 1e-9);
    // The web stands in the middle: its plate runs from y = 75 + 3 back toward the front.
    assert_eq!(web.origin, [0.0, 78.0, 0.0]);
    assert_eq!((web.ax, web.ay), (X, Z));
    let top = m.faces.iter().find(|f| f.face == Nc1Face::Over).expect("the top flange");
    assert_eq!(top.plate.holes.len(), 1);
    assert_eq!(top.origin, [0.0, 0.0, 290.0]);
    // The coped web: 1000 × 300 less the 80 × 50 corner, and the hole.
    let web_area = 1000.0 * 300.0 - 80.0 * 50.0 - std::f64::consts::PI * 11.0 * 11.0;
    assert!((web.plate.area() - web_area).abs() < 1e-6, "{}", web.plate.area());
    // A flange without an outline is its full rectangle.
    let bottom = m.faces.iter().find(|f| f.face == Nc1Face::Under).expect("the bottom flange");
    assert!((bottom.plate.area() - 150_000.0).abs() < 1e-6);
    assert!(m.losses.iter().any(|l| l.code == "nc1.section-radius"));
}

#[test]
fn an_angle_is_two_legs_meeting_at_the_heel() {
    let text = format!("{}BO\n u 50.0 63.5 18.0\nEN\n", head("L", "L4X4X1/4", [500.0, 101.6, 101.6, 6.35, 6.35, 9.5]));
    let m = member(&read_nc1(&text).expect("reads"), None, None).expect("a member");
    assert_eq!(m.section, Section::Angle);
    assert_eq!(m.faces.len(), 2);
    let leg = m.faces.iter().find(|f| f.face == Nc1Face::Under).expect("the lying leg");
    assert_eq!(leg.plate.holes.len(), 1);
    assert_eq!((leg.origin, leg.ax, leg.ay), ([0.0; 3], X, Y));
}

#[test]
fn a_tube_has_four_walls_and_a_round_bar_its_length() {
    let text = format!("{}BO\n h 100.0 76.2 20.0\nEN\n", head("M", "HSS6X6X1/4", [900.0, 152.4, 152.4, 6.35, 6.35, 12.7]));
    let m = member(&read_nc1(&text).expect("reads"), None, None).expect("a tube");
    assert_eq!(m.faces.len(), 4);
    assert_eq!(m.faces.iter().find(|f| f.face == Nc1Face::Behind).map(|f| f.plate.holes.len()), Some(1));
    let text = format!("{}EN\n", head("RU", "RB3/4", [500.0, 19.05, 19.05, 0.0, 0.0, 0.0]));
    let m = member(&read_nc1(&text).expect("reads"), None, None).expect("a bar");
    assert_eq!(m.round, Some((19.05, 0.0)));
    assert!((m.volume_hint() - std::f64::consts::PI / 4.0 * 19.05 * 19.05 * 500.0).abs() < 1e-6);
}

#[test]
fn a_plate_is_one_face_lying_flat() {
    let text = format!("{}AK\n v 0 0\n v 200 0\n v 200 100\n v 0 100\nEN\n", head("B", "PL10", [200.0, 100.0, 10.0, 10.0, 10.0, 0.0]));
    let m = member(&read_nc1(&text).expect("reads"), None, None).expect("a plate");
    assert_eq!(m.section, Section::Plate);
    assert_eq!(m.faces.len(), 1);
    assert!((m.volume_hint() - 200_000.0).abs() < 1e-6);
}

#[test]
fn unknown_codes_and_hostile_sizes_are_refusals_not_crashes() {
    let read = |t: String| read_nc1(&t).expect("reads");
    assert!(member(&read(format!("{}EN\n", head("SO", "X", [100.0, 10.0, 10.0, 1.0, 1.0, 0.0]))), None, None).is_err());
    assert!(member(&read(format!("{}EN\n", head("I", "X", [0.0, 10.0, 10.0, 1.0, 1.0, 0.0]))), None, None).is_err());
    assert!(member(&read(format!("{}EN\n", head("I", "X", [1e12, 10.0, 10.0, 1.0, 1.0, 0.0]))), None, None).is_err());
    assert!(member(&read(format!("{}EN\n", head("M", "X", [100.0, 10.0, 10.0, 6.0, 6.0, 0.0]))), None, None).is_err());
    assert!(member(&read("ST\n a\nEN\n".to_string()), None, None).is_err());
    assert!(member(&read(format!("{}EN\n", head("L", "X", [100.0, f64::NAN, 10.0, 1.0, 1.0, 0.0]))), None, None).is_err());
}

#[test]
fn file_names_and_contents_are_recognised() {
    assert!(crate::is_nc1_name("part.NC1"));
    assert!(!crate::is_nc1_name("part.dxf"));
    assert!(crate::looks_like_nc1(b"** comment\n\nST\n a\n"));
    assert!(!crate::looks_like_nc1(b"0\nSECTION\n"));
    assert!(!crate::looks_like_nc1(b"G21\nG90\n"));
}

/// A member longer than any section is deep (here 12 m) is built: the length has its own limit.
#[test]
fn a_long_member_is_built() {
    let m = member(&read_nc1(&format!("{}EN\n", head("L", "L3X3", [12_000.0, 76.2, 76.2, 6.35, 6.35, 9.5]))).expect("reads"), None, None)
        .expect("a 12 m angle");
    assert!((m.length - 12_000.0).abs() < 1e-9);
    assert!(member(&read_nc1(&format!("{}EN\n", head("L", "L", [300_000.0, 76.2, 76.2, 6.35, 6.35, 0.0]))).expect("reads"), None, None).is_err());
}

/// The volume hint counts each corner where two faces meet once.
#[test]
fn the_volume_hint_is_the_sections_area_times_its_length() {
    let vol = |code: &str, dims: [f64; 6]| {
        member(&read_nc1(&format!("{}EN\n", head(code, "X", dims))).expect("reads"), None, None).expect("a member").volume_hint()
    };
    let (l, h, b, tf, tw) = (1000.0, 300.0, 150.0, 10.0, 6.0);
    let near = |a: f64, b: f64| (a - b).abs() < b * 1e-9;
    assert!(near(vol("I", [l, h, b, tf, tw, 0.0]), l * (h * tw + 2.0 * b * tf - 2.0 * tw * tf)));
    assert!(near(vol("U", [l, h, b, tf, tw, 0.0]), l * (h * tw + 2.0 * b * tf - 2.0 * tw * tf)));
    assert!(near(vol("T", [l, h, b, tf, tw, 0.0]), l * (h * tw + b * tf - tw * tf)));
    assert!(near(vol("L", [l, 100.0, 80.0, 8.0, 8.0, 0.0]), l * (100.0 * 8.0 + 80.0 * 8.0 - 64.0)));
    assert!(near(vol("M", [l, 100.0, 100.0, 5.0, 5.0, 0.0]), l * (100.0 * 100.0 - 90.0 * 90.0)));
}
