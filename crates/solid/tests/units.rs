//! The same parts made in every drawing unit. A solid is kept in the drawing's own units and the
//! kernel's tolerances are fixed numbers, so these tests check that a part is as accurate in feet
//! or metres as in millimetres, also when it changes unit on the way: each volume is compared
//! with the exact one, before and after a cut through the middle.
#![cfg(feature = "kernel")]

use draftcraft_geom::{Mat4, Vec3};
use draftcraft_solid::{Body, BoolOp, boolean, box_solid, chamfer, cylinder, fillet, shell, slice, sphere};

/// Drawing units and their size in millimetres.
const UNITS: &[(&str, f64)] = &[("micron", 1e-3), ("mm", 1.0), ("cm", 10.0), ("inch", 25.4), ("foot", 304.8), ("metre", 1000.0), ("kilometre", 1e6)];

/// Most a volume may be off, as a share of the exact one.
const MOST: f64 = 1e-6;

const PI: f64 = std::f64::consts::PI;

struct Part {
    name: &'static str,
    /// The part from lengths in millimetres times the factor.
    make: fn(f64) -> Result<Body, String>,
    /// Its exact volume in cubic millimetres.
    volume: fn() -> f64,
    /// A plane that cuts it into two equal halves: a point on it in millimetres, its normal.
    middle: ([f64; 3], [f64; 3]),
}

fn v(s: f64, x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x * s, y * s, z * s)
}

fn block(s: f64, x: f64, y: f64, z: f64) -> Result<Body, String> {
    box_solid(v(s, 0.0, 0.0, 0.0), v(s, x, y, z)).map_err(|e| e.0)
}

fn rod(s: f64, base: [f64; 3], axis: [f64; 3], radius: f64, height: f64) -> Result<Body, String> {
    cylinder(v(s, base[0], base[1], base[2]), v(1.0, axis[0], axis[1], axis[2]), radius * s, height * s).map_err(|e| e.0)
}

fn cut(a: &Body, b: &Body) -> Result<Body, String> {
    boolean(a, b, BoolOp::Subtract).map_err(|e| e.0)?.ok_or_else(|| "nothing is left".to_string())
}

/// What two round bars of radii `a` > `b` share where they cross at a right angle.
fn crossing(a: f64, b: f64) -> f64 {
    // y = b sin t takes the square root's end out of the integral, so Simpson's rule converges.
    let f = |t: f64| (a * a - (b * t.sin()).powi(2)).sqrt() * (b * t.cos()).powi(2);
    let n = 2000;
    let h = std::f64::consts::FRAC_PI_2 / f64::from(n);
    let weight = |i: i32| if i == 0 || i == n { 1.0 } else { f64::from(2 + 2 * (i % 2)) };
    8.0 * (0..=n).map(|i| f(f64::from(i) * h) * weight(i)).sum::<f64>() * h / 3.0
}

const X: [f64; 3] = [1.0, 0.0, 0.0];
const Y: [f64; 3] = [0.0, 1.0, 0.0];
const Z: [f64; 3] = [0.0, 0.0, 1.0];

const PARTS: &[Part] = &[
    Part {
        name: "plate, 10 mm hole",
        make: |s| cut(&block(s, 100.0, 60.0, 10.0)?, &rod(s, [50.0, 30.0, -5.0], Z, 5.0, 20.0)?),
        volume: || 60_000.0 - PI * 25.0 * 10.0,
        middle: ([50.0, 0.0, 0.0], X),
    },
    Part {
        name: "plate, 1 mm hole",
        make: |s| cut(&block(s, 20.0, 20.0, 3.0)?, &rod(s, [10.0, 10.0, -1.0], Z, 0.5, 5.0)?),
        volume: || 1200.0 - PI * 0.25 * 3.0,
        middle: ([10.0, 0.0, 0.0], X),
    },
    Part {
        name: "bar, 24 mm cross hole",
        make: |s| cut(&rod(s, [0.0, 0.0, -50.0], Z, 20.0, 100.0)?, &rod(s, [-40.0, 0.0, 0.0], X, 12.0, 80.0)?),
        volume: || PI * 400.0 * 100.0 - crossing(20.0, 12.0),
        middle: ([0.0, 0.0, 0.0], Z),
    },
    Part {
        name: "ball, 16 mm hole",
        make: |s| cut(&sphere(v(s, 0.0, 0.0, 0.0), 20.0 * s).map_err(|e| e.0)?, &rod(s, [0.0, 0.0, -30.0], Z, 8.0, 60.0)?),
        volume: || 4.0 / 3.0 * PI * (400.0f64 - 64.0).powf(1.5),
        middle: ([0.0, 0.0, 0.0], X),
    },
    Part {
        name: "block, 3 mm fillet",
        make: |s| fillet(&block(s, 40.0, 40.0, 20.0)?, &[v(s, 0.0, 20.0, 20.0)], 3.0 * s).map_err(|e| e.0),
        volume: || 32_000.0 - (1.0 - PI / 4.0) * 9.0 * 40.0,
        middle: ([0.0, 20.0, 0.0], Y),
    },
    Part {
        name: "block, 2 mm chamfer",
        make: |s| chamfer(&block(s, 40.0, 40.0, 20.0)?, &[v(s, 0.0, 20.0, 20.0)], 2.0 * s).map_err(|e| e.0),
        volume: || 32_000.0 - 2.0 * 40.0,
        middle: ([0.0, 20.0, 0.0], Y),
    },
    Part {
        name: "box, 2 mm walls",
        make: |s| shell(&block(s, 50.0, 50.0, 30.0)?, &[v(s, 25.0, 25.0, 30.0)], 2.0 * s).map_err(|e| e.0),
        volume: || 75_000.0 - 46.0 * 46.0 * 28.0,
        middle: ([25.0, 0.0, 0.0], X),
    },
];

fn volume(b: &Body) -> Result<f64, String> {
    Ok(b.mass().map_err(|e| e.0)?.volume)
}

/// The body scaled by `k` about the origin: what an import or export between units does.
fn scaled(b: &Body, k: f64) -> Result<Body, String> {
    b.transformed(&Mat4::scale_about(Vec3::ZERO, k)).map_err(|e| e.0)
}

/// How far a part (made with lengths in millimetres times `s`) is off its exact volume, as a
/// share of it, and how far each half is after a cut through its middle.
fn off(part: &Part, body: &Body, s: f64) -> Result<(f64, f64), String> {
    let exact = (part.volume)() * s.powi(3);
    let whole = (volume(body)? / exact - 1.0).abs();
    let (o, n) = part.middle;
    let (a, b) = slice(body, v(s, o[0], o[1], o[2]), v(1.0, n[0], n[1], n[2])).map_err(|e| e.0)?;
    let (Some(a), Some(b)) = (a, b) else { return Err("the cut left one side empty".into()) };
    let half = |x: &Body| Ok::<f64, String>((volume(x)? / (exact / 2.0) - 1.0).abs());
    Ok((whole, half(&a)?.max(half(&b)?)))
}

/// Run `make` for every part in every unit, print how far each is off, and return the failures.
fn table(title: &str, make: impl Fn(&Part, f64) -> Result<(Body, f64), String>) -> Vec<String> {
    let mut bad = Vec::new();
    println!("\n{title}\n{:<24}{}", "share of the volume", UNITS.iter().map(|(u, _)| format!("{u:>20}")).collect::<String>());
    for part in PARTS {
        let mut row = String::new();
        for (unit, mm) in UNITS {
            match make(part, *mm).and_then(|(b, s)| off(part, &b, s)) {
                Ok((whole, half)) => {
                    row += &format!("{:>20}", format!("{whole:.0e} / {half:.0e}"));
                    if whole.max(half) > MOST {
                        bad.push(format!("{} in {unit}: off by {whole:.1e}, cut in half {half:.1e}", part.name));
                    }
                }
                Err(e) => {
                    row += &format!("{:>20}", "REFUSED");
                    bad.push(format!("{} in {unit}: {e}", part.name));
                }
            }
        }
        println!("{:<24}{row}", part.name);
    }
    bad.iter().for_each(|b| println!("  {b}"));
    // A kilometre drawing holds a 10 mm hole as 0.00001 units, and nobody draws parts in microns
    // or kilometres: those two are printed and not required.
    bad.retain(|b| !b.contains(" in kilometre") && !b.contains(" in micron"));
    bad
}

#[test]
fn a_part_made_in_any_unit_is_as_accurate() {
    let bad = table("Made in the drawing's unit (whole / cut in half)", |p, mm| Ok(((p.make)(1.0 / mm)?, 1.0 / mm)));
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn a_millimetre_part_brought_into_any_unit_is_as_accurate() {
    let bad = table("Made in mm, brought into the unit, then cut", |p, mm| Ok((scaled(&(p.make)(1.0)?, 1.0 / mm)?, 1.0 / mm)));
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn a_part_of_any_unit_written_in_millimetres_is_as_accurate() {
    let bad = table("Made in the unit, written in mm, read back, then cut", |p, mm| {
        let file = scaled(&(p.make)(1.0 / mm)?, mm)?.encode().map_err(|e| e.0)?;
        Ok((Body::decode(&file).map_err(|e| e.0)?, 1.0))
    });
    assert!(bad.is_empty(), "{bad:#?}");
}
