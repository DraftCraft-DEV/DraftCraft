// Copyright (c) 2026 DraftCraft Engineering Ventures {D.E.V.} and contributors.
// SPDX-License-Identifier: MIT OR Apache-2.0

use super::*;
use crate::nc1::read_nc1;

fn part(text: &str) -> Nc1Part {
    read_nc1(text).expect("reads")
}

const HEAD: &str = "ST\n a\n b\n c\n d\n e\n 1\n f\n B\n 100.0\n100.0\n100.0\n5.0\n5.0\n0.0\n";

#[test]
fn a_hole_touching_the_edge_is_left_out_and_reported() {
    let p = part(&format!("{HEAD}BO\n v 0.0 50.0 10.0\n v 50.0 50.0 10.0\nAK\n v 0 0\n v 100 0\n v 100 100\n v 0 100\nEN\n"));
    let plate = Plate::new(&p, None).expect("plate");
    assert_eq!(plate.holes.len(), 1);
    assert!(plate.losses.iter().any(|l| l.code == "nc1.hole-outside"));
}

#[test]
fn flange_holes_are_dropped_from_a_plate() {
    let p = part(&format!("{HEAD}BO\n o 50.0 50.0 10.0\nAK\n v 0 0\n v 100 0\n v 100 100\n v 0 100\nEN\n"));
    let plate = Plate::new(&p, None).expect("plate");
    assert!(plate.holes.is_empty());
    assert!(plate.losses.iter().any(|l| l.code == "nc1.hole-flange"));
}

#[test]
fn a_radius_too_small_for_its_edge_is_drawn_straight_and_reported() {
    let p = part(&format!("{HEAD}AK\n v 0 0 5.0\n v 100 0\n v 100 100\n v 0 100\nEN\n"));
    let plate = Plate::new(&p, None).expect("plate");
    assert!(plate.losses.iter().any(|l| l.code == "nc1.arc-straight" && l.severity == Severity::Degraded));
    assert!((plate.area() - 10_000.0).abs() < 1e-9);
}

/// A corner rounded the way the files write it: the radius on the corner the arc leaves from,
/// positive for counter-clockwise. The quarter circle takes r² (1 − π/4) off the square.
#[test]
fn a_rounded_corner_is_an_arc_with_its_exact_area() {
    let p = part(&format!("{HEAD}AK\n v 0 0\n v 90 0 10.0\n v 100 10\n v 100 100\n v 0 100\n v 0 0\nEN\n"));
    let plate = Plate::new(&p, None).expect("plate");
    assert!(plate.losses.iter().all(|l| l.code != "nc1.arc-straight"), "{:?}", plate.losses);
    let expected = 10_000.0 - 100.0 * (1.0 - std::f64::consts::FRAC_PI_4);
    assert!((plate.area() - expected).abs() < 1e-9, "{}", plate.area());
    let (w, h) = plate_extent(&plate.outline);
    assert!((w - 100.0).abs() < 1e-9 && (h - 100.0).abs() < 1e-9);
    // The arc leaves (90, 0) counter-clockwise round the centre (90, 10).
    let k = plate.outline.iter().position(|k| k.r > 0.0).expect("an arc");
    let next = plate.outline[(k + 1) % plate.outline.len()];
    assert_eq!(next.p, P { x: 100.0, y: 10.0 });
    let c = arc_center(plate.outline[k].p, next.p, plate.outline[k].r).expect("a centre");
    assert!((c.x - 90.0).abs() < 1e-9 && (c.y - 10.0).abs() < 1e-9, "{c:?}");
}

/// A round cut-out as the files write it: two half circles, clockwise (negative radius). It is
/// kept, as a hole of area π r², drawn as two arcs that run counter-clockwise in the sketch.
#[test]
fn a_round_cutout_made_of_two_half_circles_is_kept() {
    let p = part(&format!("{HEAD}AK\n v 0 0\n v 100 0\n v 100 100\n v 0 100\nIK\n v 40 50 -10.0\n v 60 50 -10.0\n v 40 50\nEN\n"));
    let plate = Plate::new(&p, None).expect("plate");
    assert_eq!(plate.cutouts.len(), 1, "{:?}", plate.losses);
    let expected = 10_000.0 - std::f64::consts::PI * 100.0;
    assert!((plate.area() - expected).abs() < 1e-9, "{}", plate.area());
    // Two half circles, clockwise.
    assert_eq!(plate.cutouts[0].iter().filter(|k| k.r < 0.0).count(), 2);
}

#[test]
fn bevel_angles_on_an_edge_are_reported() {
    let p = part(&format!("{HEAD}AK\n v 0 0 0 -30.0 0 0 0\n v 100 0\n v 100 100\n v 0 100\nEN\n"));
    let plate = Plate::new(&p, None).expect("plate");
    assert!(plate.losses.iter().any(|l| l.code == "nc1.edge-bevel"));
}

#[test]
fn the_volume_is_the_face_times_the_thickness() {
    let p = part(&format!("{HEAD}BO\n v 50.0 50.0 20.0\nAK\n v 0 0\n v 100 0\n v 100 100\n v 0 100\nEN\n"));
    let plate = Plate::new(&p, None).expect("plate");
    let expected = (10_000.0 - std::f64::consts::PI * 100.0) * 5.0;
    assert!((plate.volume() - expected).abs() < 1e-6);
}

#[test]
fn a_cutout_outside_the_plate_is_dropped() {
    let p = part(&format!("{HEAD}AK\n v 0 0\n v 100 0\n v 100 100\n v 0 100\nIK\n v 90 90\n v 120 90\n v 120 120\n v 90 120\nEN\n"));
    let plate = Plate::new(&p, None).expect("plate");
    assert!(plate.cutouts.is_empty());
    assert!(plate.losses.iter().any(|l| l.code == "nc1.cutout-skipped"));
}

#[test]
fn a_thickness_is_required_from_somewhere() {
    let p = part("ST\n a\n b\n c\n d\n e\n 1\n f\n B\n 100.0\n100.0\n100.0\n0.0\n0.0\n0.0\nAK\n v 0 0\n v 10 0\n v 10 10\nEN\n");
    assert!(Plate::new(&p, None).is_err());
    assert!(Plate::new(&p, Some(4.0)).is_ok());
}

/// Some programs write a sheet's thickness as the header's height and its width in the flange
/// and web fields (here 2.66 mm thick, 1844.68 mm wide): the thickness is the smallest of them.
#[test]
fn the_thickness_is_the_smallest_dimension_the_header_gives() {
    let head = "ST\n a\n b\n c\n d\n e\n 1\n PL12GA\n B\n 176.28\n2.66\n1844.68\n1844.68\n1844.68\n0.0\n";
    let p = part(&format!("{head}AK\n v 0 0\n v 176.28 0\n v 176.28 100\n v 0 100\nEN\n"));
    assert_eq!(Plate::new(&p, None).expect("plate").thickness, 2.66);
    let p = part(&format!("{HEAD}AK\n v 0 0\n v 100 0\n v 100 100\n v 0 100\nEN\n"));
    assert_eq!(Plate::new(&p, None).expect("plate").thickness, 5.0);
}

/// A slot as the files write it (here a 20.64 mm hole run 4.76 mm along y, as in the DXF saved with
/// the same part): two half circles joined by two lines, area π r² + width × run.
#[test]
fn a_slotted_hole_is_drawn_as_a_slot() {
    let p =
        part(&format!("{HEAD}BO\n v 50.0s 40.0 20.64 0.00l 0.00 4.76 0.00\n v 20.0 20.0 10.0 0.0\nAK\n v 0 0\n v 100 0\n v 100 100\n v 0 100\nEN\n"));
    let plate = Plate::new(&p, None).expect("plate");
    assert_eq!(plate.slots.len(), 1);
    assert_eq!(plate.holes.len(), 1);
    assert!(plate.losses.iter().all(|l| l.code != "nc1.hole-extra"), "a depth of 0 is a through hole: {:?}", plate.losses);
    let r: f64 = 10.32;
    let expected = 10_000.0 - (std::f64::consts::PI * r * r + 20.64 * 4.76) - std::f64::consts::PI * 25.0;
    assert!((plate.area() - expected).abs() < 1e-6, "{} vs {expected}", plate.area());
    let s = &plate.slots[0];
    assert_eq!((s.from, s.to), (P { x: 50.0, y: 40.0 }, P { x: 50.0, y: 44.76 }));
    assert_eq!(s.contour.iter().filter(|k| k.r != 0.0).count(), 2);
}

/// No outline: the plate is the header's length by its width, the larger of `height` and the
/// flange width, as thick as the smallest (here 476.25 wide and 6.35 thick, not 6.35 wide).
#[test]
fn a_plate_without_an_outline_takes_its_width_from_the_header() {
    let head = "ST\n a\n b\n c\n d\n e\n 1\n BPL1/4\n B\n 4619.63\n476.25\n6.35\n6.35\n6.35\n0.0\n";
    let p = part(&format!("{head}BO\n v 100.0 100.0 0.00\nEN\n"));
    let plate = Plate::new(&p, None).expect("plate");
    assert_eq!(plate_extent(&plate.outline), (4619.63, 476.25));
    assert_eq!(plate.thickness, 6.35);
    assert!(plate.holes.is_empty());
    assert!(plate.losses.iter().any(|l| l.code == "nc1.hole-mark"), "{:?}", plate.losses);
}

/// A slot with a hole of its width at its middle, as programs write them: the hole is part of the
/// slot, so the plate loses the slot's area once.
#[test]
fn a_hole_inside_a_slot_is_part_of_it() {
    let p = part(&format!(
        "{HEAD}BO\n v 30.0s 50.0 20.0 0.00l 40.0 0.00 0.00\n v 50.0s 50.0 20.0\n v 50.0s 50.0 20.0\nAK\n v 0 0\n v 100 0\n v 100 100\n v 0 100\nEN\n"
    ));
    let plate = Plate::new(&p, None).expect("plate");
    assert_eq!((plate.slots.len(), plate.holes.len()), (1, 0));
    let expected = 10_000.0 - (std::f64::consts::PI * 100.0 + 20.0 * 40.0);
    assert!((plate.area() - expected).abs() < 1e-6, "{}", plate.area());
    assert!(plate.losses.iter().any(|l| l.code == "nc1.hole-inside"));
}

/// `0 12.7 90`: the run of 12.7 along y turned a quarter turn counter-clockwise runs along -x.
#[test]
fn a_slot_angle_turns_its_run() {
    let p = part(&format!("{HEAD}BO\n v 50.0s 50.0 4.76 0.00l 0.00 12.70 90.00\nAK\n v 0 0\n v 100 0\n v 100 100\n v 0 100\nEN\n"));
    let plate = Plate::new(&p, None).expect("plate");
    let s = &plate.slots[0];
    assert!((s.to.x - 37.3).abs() < 1e-9 && (s.to.y - 50.0).abs() < 1e-9, "{:?}", s.to);
}

/// The box of a plate with a round end is exact: the arc's far point, not its corners.
#[test]
fn the_extent_follows_an_arc_to_its_far_point() {
    let p = part(&format!("{HEAD}AK\n v 0 0\n v 100 0 50.0\n v 100 100\n v 0 100\nEN\n"));
    let plate = Plate::new(&p, None).expect("plate");
    let (w, h) = plate_extent(&plate.outline);
    assert!((w - 150.0).abs() < 1e-9 && (h - 100.0).abs() < 1e-9, "{w} {h}");
}

/// Edges with tiny bevel angles: reported as bevels by default, taken as square with the option.
#[test]
fn small_bevels_are_square_only_when_asked() {
    let p = part(&format!("{HEAD}AK\n v 0 0 0 0.5 2 0.5 2\n v 100 0 0 3 0\n v 100 100 0 30 2\n v 0 100\nEN\n"));
    let plain = Plate::new(&p, None).expect("plate");
    assert!(plain.losses.iter().any(|l| l.code == "nc1.edge-bevel" && l.subject == "3 edge(s)"));
    assert!(!plain.losses.iter().any(|l| l.code == "nc1.edge-bevel-small"));
    let squared = Plate::new_with(&p, None, Some(5.0)).expect("plate");
    assert!(squared.losses.iter().any(|l| l.code == "nc1.edge-bevel" && l.subject == "1 edge(s)"));
    assert!(squared.losses.iter().any(|l| l.code == "nc1.edge-bevel-small" && l.subject == "2 edge(s)"));
    assert!((squared.area() - plain.area()).abs() < 1e-9);
}

/// The files round to 0.01 mm. A half circle whose radius was rounded up is still a half circle,
/// not an arc a third of a millimetre too shallow.
#[test]
fn a_half_circle_with_a_rounded_radius_is_a_half_circle() {
    // A slot 23.81 wide (radius 11.905) and 40 between its centres, clockwise.
    for r in ["11.91", "11.90", "11.905"] {
        let p = part(&format!(
            "{HEAD}AK\n v 0 0\n v 100 0\n v 100 100\n v 0 100\nIK\n v 30 30 -{r}\n v 30 53.81\n v 70 53.81 -{r}\n v 70 30\n v 30 30\nEN\n"
        ));
        let plate = Plate::new(&p, None).expect("plate");
        assert!(plate.losses.is_empty(), "{:?}", plate.losses);
        let slot = std::f64::consts::PI * 11.905 * 11.905 + 40.0 * 23.81;
        assert!((plate.area() - (10_000.0 - slot)).abs() < 1e-6, "{r}: {}", plate.area());
    }
    // An arc that is less than a half circle by more than the rounding keeps its radius.
    let mut c = vec![Corner { p: P { x: 0.0, y: 0.0 }, r: 12.0 }, Corner { p: P { x: 23.9, y: 0.0 }, r: 0.0 }];
    half_circles(&mut c, false);
    assert_eq!(c[0].r, 12.0);
}

/// Cutting a wide arc in two leaves the shape as it is, both ways round, and rounding what is left
/// moves it by no more than the rounding.
#[test]
fn wide_arcs_are_cut_in_two() {
    let slot = Slot::new(P { x: 30.0, y: 30.0 }, P { x: 70.0, y: 45.0 }, 23.81).expect("a slot").contour;
    let mut back: Contour = slot.iter().rev().copied().collect();
    let radii: Vec<f64> = (0..4).map(|i| -back[(i + 1) % 4].r).collect();
    back.iter_mut().zip(radii).for_each(|(k, r)| k.r = r);
    let round = |v: f64| (v * 100.0).round() / 100.0;
    for c in [slot, back] {
        let cut = narrow_arcs(&c, true);
        assert_eq!(cut.len(), 6);
        assert!((contour_area(&cut) - contour_area(&c)).abs() < 1e-9);
        let rounded: Contour = cut.iter().map(|k| Corner { p: P { x: round(k.p.x), y: round(k.p.y) }, r: round(k.r) }).collect();
        assert!((contour_area(&rounded) - contour_area(&c)).abs() < 1.0, "{} {}", contour_area(&rounded), contour_area(&c));
        let ((w, h), (w2, h2)) = (plate_extent(&c), plate_extent(&rounded));
        assert!((w - w2).abs() < 0.03 && (h - h2).abs() < 0.03, "{w} {w2} {h} {h2}");
        assert_eq!(narrow_arcs(&cut, true).len(), 6, "cut once is enough");
    }
    // A quarter circle stays whole, and an open path has no arc after its last point.
    let quarter = [Corner { p: P { x: 0.0, y: 0.0 }, r: 10.0 }, Corner { p: P { x: 10.0, y: 10.0 }, r: 10.0 }];
    assert_eq!(narrow_arcs(&quarter, false).len(), 2);
}

/// A radius a little too small for the arc's ends means the half circle: drawn straight, the plate
/// lost a whole round end, or the opening that two of them make.
#[test]
fn a_half_circle_whose_radius_is_a_little_too_small_is_an_arc() {
    let pi = std::f64::consts::PI;
    for (contour, area) in [
        // A round opening 69.86 wide, radius 34.92.
        ("v 15 50 -34.92\n v 84.86 50 -34.92\n v 15 50", pi * 34.93 * 34.93),
        // A slot 28.57 wide, radius 14.27, 40 between its centres.
        ("v 30 30 -14.27\n v 30 58.57\n v 70 58.57 -14.27\n v 70 30\n v 30 30", pi * 14.285 * 14.285 + 40.0 * 28.57),
    ] {
        let p = part(&format!("{HEAD}AK\n v 0 0\n v 100 0\n v 100 100\n v 0 100\nIK\n {contour}\nEN\n"));
        let plate = Plate::new(&p, None).expect("plate");
        assert!(plate.losses.is_empty(), "{:?}", plate.losses);
        assert_eq!(plate.cutouts.len(), 1);
        assert!((plate.area() - (10_000.0 - area)).abs() < 1e-6, "{}", plate.area());
    }
    // A radius that is clearly another arc's is not guessed at.
    let mut c = vec![Corner { p: P { x: 0.0, y: 0.0 }, r: 12.0 }, Corner { p: P { x: 24.1, y: 0.0 }, r: 0.0 }];
    half_circles(&mut c, false);
    assert_eq!(c[0].r, 12.0);
}
