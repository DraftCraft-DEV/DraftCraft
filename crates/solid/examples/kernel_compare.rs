//! Builds a solid with each operation DraftCraft offers, in several sizes and places, and prints one
//! line per solid: its volume, area, centre, extents, faces, edges and display mesh, the lines of its
//! view and of its section, its volume after the kernel's own format, after STEP and after ACIS, and the
//! kinds of ACIS records it is written as, which is what AutoCAD gets. Then random
//! booleans, checked against each other (`A ∪ B` and `A ∩ B` have the volume of A and B together),
//! random fillets, booleans of solids drawn on a grid, which often touch, parts built up of these, and
//! what is done to solids that touch held against the same done to each by itself. Last a body of a
//! hundred pieces and a plate with 400 holes, for the time they take. It is for comparing two versions of
//! the kernel (docs/solids.md, "Moving to another version of the kernel"):
//!
//! `cargo run -p draftcraft-solid --features kernel --example kernel_compare -- [DIR] [I/N] > out.tsv`
//! keeps each body in DIR as a drawing stores it. `… -- --read DIR [I/N]` prints the line of each body
//! found there: what one version saved, opened with the other. With `I/N` (say `0/3`) only every N-th
//! line is made, from the I-th: run N at once to use N cores and put their lines together. `--only A,B`
//! makes the lines whose names contain A or B. `… -- --diff OLD.tsv NEW.tsv` says how the lines of two
//! runs differ.

use draftcraft_geom::{Mat4, Vec2, Vec3};
use draftcraft_solid::step::{StepHeader, StepSolid, read_step, write_step};
use draftcraft_solid::{
    Body, BoolOp, Carry, Curve3, Frame, Profile, Seen, Seg, SolidError, acis, boolean, box_solid, chamfer, cone, cylinder, extrude, fillet,
    frame_square_to, loft, loft_to_point, offset_faces, profile_section, project, revolve, section, shell, slice, sphere, sweep, torus, union,
};
use std::collections::BTreeMap;
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, FRAC_PI_6, PI, TAU};
use std::path::{Path, PathBuf};
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

type Res = Result<Body, SolidError>;

fn err(m: &str) -> SolidError {
    SolidError(m.into())
}

fn v2(x: f64, y: f64) -> Vec2 {
    Vec2::new(x, y)
}

fn v3(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

/// A closed chain of straight lines through `pts`.
fn chain(pts: &[(f64, f64)], s: f64) -> Vec<Seg> {
    let p: Vec<Vec2> = pts.iter().map(|(x, y)| v2(x * s, y * s)).collect();
    p.iter().zip(p.iter().cycle().skip(1)).map(|(a, b)| Seg::Line { a: *a, b: *b }).collect()
}

fn circle(x: f64, y: f64, r: f64, s: f64) -> Vec<Seg> {
    vec![Seg::Arc { center: v2(x * s, y * s), radius: r * s, start: 0.0, sweep: TAU }]
}

/// A slot of half width `r` between two centres at the height `y`, its ends half circles.
fn slot(x0: f64, x1: f64, y: f64, r: f64, s: f64) -> Vec<Seg> {
    vec![
        Seg::Line { a: v2(x0 * s, (y - r) * s), b: v2(x1 * s, (y - r) * s) },
        Seg::Arc { center: v2(x1 * s, y * s), radius: r * s, start: -FRAC_PI_2, sweep: PI },
        Seg::Line { a: v2(x1 * s, (y + r) * s), b: v2(x0 * s, (y + r) * s) },
        Seg::Arc { center: v2(x0 * s, y * s), radius: r * s, start: FRAC_PI_2, sweep: PI },
    ]
}

fn plain(outer: Vec<Seg>) -> Profile {
    Profile { outer, holes: Vec::new() }
}

/// Several bodies as one, so that one line of numbers tells about all of them.
fn one(bodies: Vec<Body>) -> Res {
    let mut all = bodies.into_iter();
    let first = all.next().ok_or_else(|| err("no solid"))?;
    all.try_fold(first, |a, b| kept(boolean(&a, &b, BoolOp::Union)?))
}

fn kept(b: Option<Body>) -> Res {
    b.ok_or_else(|| err("nothing left"))
}

/// A unit's part in a size `s` at `at`.
struct Place {
    s: f64,
    at: Vec3,
}

impl Place {
    fn p(&self, x: f64, y: f64, z: f64) -> Vec3 {
        self.at + v3(x, y, z) * self.s
    }
    fn frame(&self) -> Frame {
        Frame { origin: self.at, ..Frame::xy(0.0) }
    }
    fn cube(&self, a: (f64, f64, f64), b: (f64, f64, f64)) -> Res {
        box_solid(self.p(a.0, a.1, a.2), self.p(b.0, b.1, b.2))
    }
    fn rod(&self, base: (f64, f64, f64), axis: Vec3, r: f64, h: f64) -> Res {
        cylinder(self.p(base.0, base.1, base.2), axis, r * self.s, h * self.s)
    }
    fn plate(&self) -> Profile {
        let mut holes: Vec<Vec<Seg>> = (0..5).map(|i| circle(15.0 + 17.0 * f64::from(i), 10.0, 4.0, self.s)).collect();
        holes.push(slot(30.0, 60.0, 30.0, 5.0, self.s));
        Profile { outer: chain(&[(0.0, 0.0), (100.0, 0.0), (100.0, 40.0), (0.0, 40.0)], self.s), holes }
    }
    fn beam(&self) -> Profile {
        let p = [
            (0.0, 0.0),
            (20.0, 0.0),
            (20.0, 2.0),
            (11.0, 2.0),
            (11.0, 28.0),
            (20.0, 28.0),
            (20.0, 30.0),
            (0.0, 30.0),
            (0.0, 28.0),
            (9.0, 28.0),
            (9.0, 2.0),
            (0.0, 2.0),
        ];
        plain(chain(&p, self.s))
    }
}

type Make = fn(&Place) -> Res;

/// The solids that need no other solid, and what the profiles give.
const MADE: &[(&str, Make)] = &[
    ("box", |w| w.cube((0.0, 0.0, 0.0), (10.0, 20.0, 5.0))),
    ("cylinder", |w| w.rod((0.0, 0.0, 0.0), Vec3::Z, 5.0, 20.0)),
    ("cylinder-tilted", |w| w.rod((1.0, 2.0, 3.0), v3(1.0, 1.0, 1.0), 5.0, 20.0)),
    ("cone", |w| cone(w.p(0.0, 0.0, 0.0), Vec3::Z, 8.0 * w.s, 0.0, 12.0 * w.s)),
    ("cone-cut", |w| cone(w.p(0.0, 0.0, 0.0), v3(0.0, 1.0, 1.0), 8.0 * w.s, 3.0 * w.s, 12.0 * w.s)),
    ("sphere", |w| sphere(w.p(0.0, 0.0, 0.0), 7.0 * w.s)),
    ("torus", |w| torus(w.p(0.0, 0.0, 0.0), 20.0 * w.s, 4.0 * w.s)),
    ("extrude-plate", |w| one(extrude(&w.frame(), &w.plate(), 10.0 * w.s, 0.0)?)),
    ("extrude-beam", |w| one(extrude(&w.frame(), &w.beam(), 500.0 * w.s, 0.0)?)),
    ("extrude-down", |w| one(extrude(&w.frame(), &w.beam(), -50.0 * w.s, 0.0)?)),
    ("extrude-slot", |w| one(extrude(&w.frame(), &plain(slot(0.0, 40.0, 0.0, 11.9, w.s)), 8.0 * w.s, 0.0)?)),
    ("extrude-taper-in", |w| one(extrude(&w.frame(), &plain(chain(&[(0.0, 0.0), (40.0, 0.0), (40.0, 30.0), (0.0, 30.0)], w.s)), 20.0 * w.s, 0.2)?)),
    ("extrude-taper-out", |w| one(extrude(&w.frame(), &plain(slot(0.0, 40.0, 0.0, 10.0, w.s)), 15.0 * w.s, -0.1)?)),
    ("extrude-taper-holes", |w| one(extrude(&w.frame(), &w.plate(), 10.0 * w.s, 0.05)?)),
    ("revolve-ring", |w| turned(w, &chain(&[(10.0, 0.0), (14.0, 0.0), (14.0, 6.0), (10.0, 6.0)], w.s), TAU)),
    ("revolve-part", |w| turned(w, &chain(&[(10.0, 0.0), (14.0, 0.0), (12.0, 6.0)], w.s), 1.25 * PI)),
    ("revolve-round", |w| turned(w, &circle(20.0, 0.0, 6.0, w.s), FRAC_PI_2)),
    ("revolve-on-axis", |w| turned(w, &chain(&[(0.0, 0.0), (9.0, 0.0), (4.0, 12.0), (0.0, 12.0)], w.s), TAU)),
];

fn turned(w: &Place, outer: &[Seg], angle: f64) -> Res {
    one(revolve(&w.frame(), &plain(outer.to_vec()), Vec2::ZERO, v2(0.0, 1.0), angle)?)
}

/// The operations on solids.
const CHANGED: &[(&str, Make)] = &[
    ("union-boxes", |w| kept(boolean(&w.cube((0.0, 0.0, 0.0), (10.0, 10.0, 10.0))?, &w.cube((5.0, 5.0, 5.0), (15.0, 15.0, 15.0))?, BoolOp::Union)?)),
    ("union-faces-meet", |w| {
        kept(boolean(&w.cube((0.0, 0.0, 0.0), (10.0, 10.0, 10.0))?, &w.cube((10.0, 0.0, 0.0), (20.0, 10.0, 10.0))?, BoolOp::Union)?)
    }),
    ("union-faces-overlap", |w| {
        kept(boolean(&w.cube((0.0, 0.0, 0.0), (10.0, 10.0, 10.0))?, &w.cube((10.0, 3.0, 0.0), (20.0, 13.0, 10.0))?, BoolOp::Union)?)
    }),
    ("subtract-hole", |w| {
        kept(boolean(&w.cube((0.0, 0.0, 0.0), (20.0, 20.0, 10.0))?, &w.rod((10.0, 10.0, -1.0), Vec3::Z, 4.0, 12.0)?, BoolOp::Subtract)?)
    }),
    ("subtract-hole-flush", |w| {
        kept(boolean(&w.cube((0.0, 0.0, 0.0), (20.0, 20.0, 10.0))?, &w.rod((10.0, 10.0, 0.0), Vec3::Z, 4.0, 10.0)?, BoolOp::Subtract)?)
    }),
    ("subtract-hole-tangent", |w| {
        kept(boolean(&w.cube((0.0, 0.0, 0.0), (20.0, 20.0, 10.0))?, &w.rod((4.0, 10.0, -1.0), Vec3::Z, 4.0, 12.0)?, BoolOp::Subtract)?)
    }),
    ("intersect-rods", |w| {
        kept(boolean(&w.rod((0.0, 0.0, -20.0), Vec3::Z, 6.0, 40.0)?, &w.rod((-20.0, 0.0, 0.0), Vec3::X, 6.0, 40.0)?, BoolOp::Intersect)?)
    }),
    ("union-pipe-tee", |w| {
        kept(boolean(&w.rod((0.0, 0.0, -20.0), Vec3::Z, 6.0, 40.0)?, &w.rod((0.0, 0.0, 0.0), Vec3::X, 4.0, 20.0)?, BoolOp::Union)?)
    }),
    ("intersect-ball-box", |w| {
        kept(boolean(&sphere(w.p(0.0, 0.0, 0.0), 8.0 * w.s)?, &w.cube((-1.0, -2.0, -3.0), (10.0, 10.0, 10.0))?, BoolOp::Intersect)?)
    }),
    ("subtract-torus", |w| {
        kept(boolean(&w.rod((0.0, 0.0, -5.0), Vec3::Z, 20.0, 10.0)?, &torus(w.p(0.0, 0.0, 5.0), 14.0 * w.s, 2.0 * w.s)?, BoolOp::Subtract)?)
    }),
    ("slice-below", |w| kept(slice(&w.cube((0.0, 0.0, 0.0), (10.0, 20.0, 30.0))?, w.p(5.0, 10.0, 15.0), v3(1.0, 1.0, 1.0))?.0)),
    ("slice-above", |w| kept(slice(&w.rod((0.0, 0.0, 0.0), Vec3::Z, 5.0, 20.0)?, w.p(0.0, 0.0, 10.0), v3(0.0, 1.0, 2.0))?.1)),
    ("fillet-edge", |w| fillet(&w.cube((0.0, 0.0, 0.0), (20.0, 20.0, 10.0))?, &[w.p(10.0, 0.0, 10.0)], 3.0 * w.s)),
    ("fillet-top", |w| fillet(&w.cube((0.0, 0.0, 0.0), (20.0, 20.0, 10.0))?, &top_edges(w), 2.0 * w.s)),
    ("fillet-upright", |w| fillet(&w.cube((0.0, 0.0, 0.0), (20.0, 20.0, 10.0))?, &upright_edges(w), 4.0 * w.s)),
    ("fillet-all", |w| fillet(&w.cube((0.0, 0.0, 0.0), (20.0, 20.0, 10.0))?, &all_edges(w), 1.5 * w.s)),
    ("fillet-rim", |w| fillet(&w.rod((0.0, 0.0, 0.0), Vec3::Z, 8.0, 10.0)?, &[w.p(8.0, 0.0, 10.0)], 2.0 * w.s)),
    ("fillet-hole", |w| fillet(&holed(w)?, &[w.p(14.0, 10.0, 10.0)], w.s)),
    ("chamfer-edge", |w| chamfer(&w.cube((0.0, 0.0, 0.0), (20.0, 20.0, 10.0))?, &[w.p(10.0, 0.0, 10.0)], 3.0 * w.s)),
    ("chamfer-all", |w| chamfer(&w.cube((0.0, 0.0, 0.0), (20.0, 20.0, 10.0))?, &all_edges(w), 1.5 * w.s)),
    ("chamfer-hole", |w| chamfer(&holed(w)?, &[w.p(14.0, 10.0, 10.0)], w.s)),
    ("shell-open", |w| shell(&w.cube((0.0, 0.0, 0.0), (20.0, 20.0, 10.0))?, &[w.p(10.0, 10.0, 10.0)], w.s)),
    ("shell-cylinder", |w| shell(&w.rod((0.0, 0.0, 0.0), Vec3::Z, 8.0, 20.0)?, &[w.p(0.0, 0.0, 20.0)], 1.5 * w.s)),
    ("shell-rounded", |w| {
        shell(&fillet(&w.cube((0.0, 0.0, 0.0), (20.0, 20.0, 10.0))?, &upright_edges(w), 4.0 * w.s)?, &[w.p(10.0, 10.0, 10.0)], w.s)
    }),
    ("press-out", |w| offset_faces(&holed(w)?, &[w.p(20.0, 10.0, 5.0)], 5.0 * w.s)),
    ("press-in", |w| offset_faces(&holed(w)?, &[w.p(2.0, 2.0, 10.0)], -3.0 * w.s)),
    ("press-hole", |w| offset_faces(&holed(w)?, &[w.p(14.0, 10.0, 5.0)], w.s)),
    ("turned", |w| holed(w)?.transformed(&about(w.at, v3(1.0, 2.0, 3.0), 0.7))),
    ("mirrored", |w| {
        holed(w)?.transformed(&Mat4 { m: [[-1.0, 0.0, 0.0, 2.0 * w.at.x], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]] })
    }),
    ("scaled", |w| holed(w)?.transformed(&Mat4 { m: [[25.4, 0.0, 0.0, 0.0], [0.0, 25.4, 0.0, 0.0], [0.0, 0.0, 25.4, 0.0], [0.0, 0.0, 0.0, 1.0]] })),
];

fn top_edges(w: &Place) -> Vec<Vec3> {
    vec![w.p(10.0, 0.0, 10.0), w.p(20.0, 10.0, 10.0), w.p(10.0, 20.0, 10.0), w.p(0.0, 10.0, 10.0)]
}

fn upright_edges(w: &Place) -> Vec<Vec3> {
    vec![w.p(0.0, 0.0, 5.0), w.p(20.0, 0.0, 5.0), w.p(20.0, 20.0, 5.0), w.p(0.0, 20.0, 5.0)]
}

fn all_edges(w: &Place) -> Vec<Vec3> {
    let mut e = top_edges(w);
    e.extend(upright_edges(w));
    e.extend([w.p(10.0, 0.0, 0.0), w.p(20.0, 10.0, 0.0), w.p(10.0, 20.0, 0.0), w.p(0.0, 10.0, 0.0)]);
    e
}

fn holed(w: &Place) -> Res {
    kept(boolean(&w.cube((0.0, 0.0, 0.0), (20.0, 20.0, 10.0))?, &w.rod((10.0, 10.0, -1.0), Vec3::Z, 4.0, 12.0)?, BoolOp::Subtract)?)
}

/// A turn by `angle` about `axis` through `at`.
fn about(at: Vec3, axis: Vec3, angle: f64) -> Mat4 {
    let u = axis * (1.0 / axis.len());
    let (s, c) = angle.sin_cos();
    let turn = |p: Vec3| p * c + u.cross(p) * s + u * (u.dot(p) * (1.0 - c));
    let (x, y, z) = (turn(Vec3::X), turn(Vec3::Y), turn(Vec3::Z));
    let t = at - turn(at);
    Mat4 { m: [[x.x, y.x, z.x, t.x], [x.y, y.y, z.y, t.y], [x.z, y.z, z.z, t.z], [0.0, 0.0, 0.0, 1.0]] }
}

/// Sweeps and lofts.
const CARRIED: &[(&str, Make)] = &[
    ("sweep-line", |w| swept(w, &circle(0.0, 0.0, 2.0, w.s), &[line(w, (0.0, 0.0, 0.0), (0.0, 0.0, 50.0))], Carry::Follow)),
    ("sweep-arc", |w| swept(w, &circle(0.0, 0.0, 2.0, w.s), &[bend(w)], Carry::Follow)),
    ("sweep-arc-square", |w| swept(w, &chain(&[(-2.0, -2.0), (2.0, -2.0), (2.0, 2.0), (-2.0, 2.0)], w.s), &[bend(w)], Carry::Follow)),
    ("sweep-corners", |w| swept(w, &circle(0.0, 0.0, 2.0, w.s), &bent(w), Carry::Follow)),
    ("sweep-corners-square", |w| swept(w, &chain(&[(-2.0, -1.0), (2.0, -1.0), (2.0, 1.0), (-2.0, 1.0)], w.s), &bent(w), Carry::Follow)),
    ("sweep-spline", |w| swept(w, &circle(0.0, 0.0, 1.5, w.s), &[wave(w)], Carry::Follow)),
    ("sweep-spline-unturned", |w| swept(w, &circle(0.0, 0.0, 1.5, w.s), &[wave(w)], Carry::Translate)),
    ("loft-ruled", |w| loft(&[ring(w, 0.0, 10.0, 0.0)?, ring(w, 15.0, 6.0, FRAC_PI_4)?], true)),
    ("loft-smooth", |w| loft(&[ring(w, 0.0, 10.0, 0.0)?, ring(w, 15.0, 6.0, 0.0)?, ring(w, 30.0, 9.0, 0.0)?], false)),
    ("loft-round-square", |w| loft(&[profile_section(&w.frame(), &plain(circle(0.0, 0.0, 8.0, w.s)))?, ring(w, 20.0, 10.0, FRAC_PI_4)?], true)),
    ("loft-point", |w| loft_to_point(&ring(w, 0.0, 10.0, FRAC_PI_6)?, w.p(1.0, 2.0, 25.0))),
];

fn swept(w: &Place, outer: &[Seg], path: &[Curve3], carry: Carry) -> Res {
    let first = path.first().ok_or_else(|| err("no path"))?;
    let along = first.start_tangent().ok_or_else(|| err("no direction"))?;
    sweep(&frame_square_to(first.start(), along, &w.frame())?, &plain(outer.to_vec()), path, carry)
}

fn line(w: &Place, a: (f64, f64, f64), b: (f64, f64, f64)) -> Curve3 {
    Curve3::Line { a: w.p(a.0, a.1, a.2), b: w.p(b.0, b.1, b.2) }
}

fn bend(w: &Place) -> Curve3 {
    Curve3::Arc { center: w.p(30.0, 0.0, 0.0), axis: Vec3::Y, reference: -Vec3::X, radius: 30.0 * w.s, start: 0.0, end: FRAC_PI_2 }
}

/// A path with two sharp corners.
fn bent(w: &Place) -> Vec<Curve3> {
    let p = [(0.0, 0.0, 0.0), (0.0, 0.0, 30.0), (25.0, 0.0, 30.0), (25.0, 40.0, 45.0)];
    p.iter().zip(p.iter().skip(1)).map(|(a, b)| line(w, *a, *b)).collect()
}

fn wave(w: &Place) -> Curve3 {
    let points = [(0.0, 0.0, 0.0), (0.0, 0.0, 15.0), (20.0, 5.0, 30.0), (0.0, 10.0, 45.0), (10.0, 0.0, 60.0)];
    Curve3::Nurbs {
        degree: 3,
        points: points.iter().map(|(x, y, z)| (w.p(*x, *y, *z), 1.0)).collect(),
        knots: vec![0.0, 0.0, 0.0, 0.0, 0.5, 1.0, 1.0, 1.0, 1.0],
    }
}

/// A square cross section of half diagonal `r` at the height `z`, turned by `angle`.
fn ring(w: &Place, z: f64, r: f64, angle: f64) -> Result<Vec<Curve3>, SolidError> {
    let pts: Vec<(f64, f64)> = (0..4).map(|i| angle + FRAC_PI_2 * f64::from(i)).map(|a| (r * a.cos(), r * a.sin())).collect();
    profile_section(&Frame { origin: w.p(0.0, 0.0, z), ..Frame::xy(0.0) }, &plain(chain(&pts, w.s)))
}

/// The same numbers on every run.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, lo: f64, hi: f64) -> f64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        lo + (hi - lo) * ((self.0 >> 40) as f64 / (1u64 << 24) as f64)
    }
    fn dir(&mut self) -> Vec3 {
        let v = v3(self.roll(-1.0, 1.0), self.roll(-1.0, 1.0), self.roll(-1.0, 1.0));
        if v.len() > 0.1 { v } else { Vec3::Z }
    }
    /// A solid of a random kind and size near the origin, turned at random.
    fn body(&mut self) -> Res {
        let at = v3(self.roll(-6.0, 6.0), self.roll(-6.0, 6.0), self.roll(-6.0, 6.0));
        let (a, b, c) = (self.roll(3.0, 12.0), self.roll(3.0, 12.0), self.roll(3.0, 12.0));
        let (axis, angle) = (self.dir(), self.roll(0.0, TAU));
        match self.roll(0.0, 5.0) as u32 {
            0 => cylinder(at, axis, a / 2.0, b * 2.0),
            1 => cone(at, axis, a, a / 3.0, b * 1.5),
            2 => sphere(at, a),
            3 => torus(at, a + 3.0, b / 5.0)?.transformed(&about(at, axis, angle)),
            _ => box_solid(at, at + v3(a, b, c))?.transformed(&about(at, axis, angle)),
        }
    }
}

/// A solid as people draw them: its place and size whole numbers, its axis along X, Y or Z. Two of
/// these often have faces that lie on each other, touch along a line or share an axis.
fn snapped(d: &mut Dice) -> Res {
    let mut whole = |lo: f64, hi: f64| d.roll(lo, hi).floor();
    let at = v3(whole(-3.0, 4.0), whole(-3.0, 4.0), whole(-3.0, 4.0));
    let axis = [Vec3::X, Vec3::Y, Vec3::Z, -Vec3::X].get(whole(0.0, 4.0) as usize).copied().unwrap_or(Vec3::Z);
    let (r, h) = (whole(1.0, 5.0), whole(1.0, 7.0));
    match whole(0.0, 7.0) as u32 {
        0 | 1 => box_solid(at, at + v3(r, h, whole(1.0, 6.0))),
        2 | 3 => cylinder(at, axis, r, h),
        4 => cone(at, axis, r, (r - 1.0 - whole(0.0, 2.0)).max(0.0), h),
        5 => sphere(at, r),
        _ => torus(at, r + 2.0, whole(1.0, 3.0)),
    }
}

fn volume(b: &Body) -> f64 {
    b.mass().map_or(f64::NAN, |m| m.volume)
}

/// The body as DraftCraft takes it into a drawing: drawn, saved, and read again by the next command. One
/// that can't be drawn or read is refused there.
fn taken(b: Body) -> Res {
    b.display(0.0)?;
    Body::decode(&b.encode()?)
}

/// What a boolean leaves (`None` for nothing), or why it is refused.
fn left(a: &Body, b: &Body, op: BoolOp) -> Result<Option<Body>, SolidError> {
    boolean(a, b, op)?.map(taken).transpose()
}

/// Two solids: the volumes of their union, difference and intersection, and by how much these miss
/// adding up, as a part of the whole.
fn combined(a: Res, b: Res) -> String {
    let (a, b) = match (a.and_then(taken), b.and_then(taken)) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(e), _) | (_, Err(e)) => return format!("refused\t{e}"),
    };
    let (va, vb) = (volume(&a), volume(&b));
    let [u, s, x] =
        [BoolOp::Union, BoolOp::Subtract, BoolOp::Intersect].map(|op| left(&a, &b, op).map(|r| r.as_ref().map_or(0.0, volume)).map_err(|e| e.0));
    match (&u, &s, &x) {
        (Ok(u), Ok(s), Ok(x)) => {
            let miss = ((u + x - va - vb).abs()).max((s + x - va).abs()) / (va + vb);
            format!("{}\t{u:.9e}\t{s:.9e}\t{x:.9e}\t{miss:.1e}", if miss < 1e-3 { "ok" } else { "WRONG" })
        }
        _ => format!(
            "refused\t{}",
            [u, s, x].iter().map(|r| r.as_ref().map_or_else(String::clone, |v| format!("{v:.9e}"))).collect::<Vec<_>>().join(" | ")
        ),
    }
}

/// A part built up from solids drawn on a grid, as people do: joined to, cut out, an edge rounded in
/// between. At each step the three booleans are held against each other.
fn built_up(d: &mut Dice) -> String {
    let mut part = match snapped(d).and_then(taken) {
        Ok(b) => b,
        Err(e) => return format!("refused\t{e}"),
    };
    let (mut made, mut refused, mut wrong) = (0, 0, Vec::new());
    let mut why = Vec::new();
    for step in 0..8 {
        let Ok(whole) = part.mass() else { break };
        if d.roll(0.0, 1.0) < 0.25 {
            // The edge nearest a point somewhere in the part.
            let at = v3(d.roll(whole.min.x, whole.max.x), d.roll(whole.min.y, whole.max.y), d.roll(whole.min.z, whole.max.z));
            match fillet(&part, &[at], 0.25).and_then(taken) {
                Ok(b) if b.mass().is_ok() => (part, made) = (b, made + 1),
                Ok(_) => wrong.push(format!("{step} fillet: no volume")),
                Err(e) => (refused, _) = (refused + 1, why.push(format!("{step} fillet: {e}"))),
            }
            continue;
        }
        let Ok(tool) = snapped(d).and_then(taken) else { continue };
        let results = [BoolOp::Union, BoolOp::Subtract, BoolOp::Intersect].map(|op| left(&part, &tool, op));
        let mut volumes = Vec::new();
        for (op, r) in ["union", "subtract", "intersect"].iter().zip(&results) {
            match r.as_ref().map(|b| b.as_ref().map_or(Ok(0.0), |b| b.mass().map(|m| m.volume))) {
                Ok(Ok(v)) => volumes.push(v),
                Ok(Err(e)) => wrong.push(format!("{step} {op}: no volume: {e}")),
                Err(e) => (refused, _) = (refused + 1, why.push(format!("{step} {op}: {e}"))),
            }
        }
        let (a, b) = (whole.volume, volume(&tool));
        if let [u, s, x] = volumes[..]
            && ((u + x - a - b).abs()).max((s + x - a).abs()) > 1e-6 * (a + b)
        {
            wrong.push(format!("{step} volumes {a} and {b} give {volumes:?}"));
        }
        let [joined, cut, _] = results;
        if let Ok(Some(b)) = if d.roll(0.0, 1.0) < 0.6 { joined } else { cut }
            && b.mass().is_ok()
        {
            (part, made) = (b, made + 1);
        }
    }
    let state = if wrong.is_empty() { "ok" } else { "WRONG" };
    let said: Vec<String> = wrong.iter().chain(&why).cloned().collect();
    let counts = format!("{made} made {refused} refused {} wrong", wrong.len());
    format!("{state}\t{counts}\t{:.9e}\t{} faces\t{}", volume(&part), part.face_count(), said.join(" | "))
}

/// A solid drawn on the grid and moved against a side of `a`, if it touches that.
fn beside(d: &mut Dice, a: &Body) -> Option<Body> {
    let b = taken(snapped(d).ok()?).ok()?;
    let ((a0, a1), (b0, b1)) = (a.bounds().ok()?, b.bounds().ok()?);
    let mut by = Mat4::IDENTITY;
    let along = d.roll(0.0, 3.0) as u32;
    match along {
        0 => by.m[0][3] = a1.x - b0.x,
        1 => by.m[1][3] = a1.y - b0.y,
        _ => by.m[2][3] = a1.z - b0.z,
    }
    // Side by side, not past each other: most pairs are ruled out without asking the kernel.
    let beside = |lo: f64, hi: f64, l: f64, h: f64| lo <= h && l <= hi;
    let beside = [beside(a0.x, a1.x, b0.x, b1.x), beside(a0.y, a1.y, b0.y, b1.y), beside(a0.z, a1.z, b0.z, b1.z)];
    if beside.iter().enumerate().any(|(i, near)| i as u32 != along && !near) {
        return None;
    }
    let b = b.transformed(&by).ok()?;
    a.meets(&b).ok()?.then_some(b)
}

/// Solids drawn on a grid as one body, two or `three`, each moved against another so that they touch at a
/// point or along a line: an edge of one rounded and bevelled, a face moved out and in, the walls hollowed.
/// Each is held against the same done to the solid by itself, the others joined to it afterwards.
fn touching(d: &mut Dice, three: bool) -> String {
    let join = |a: &Body, b: &Body| kept(left(a, b, BoolOp::Union)?);
    let pair = (0..1000).find_map(|_| {
        let a = taken(snapped(d).ok()?).ok()?;
        let b = beside(d, &a)?;
        let both = join(&a, &b).ok()?;
        (both.solid_count() == Ok(2)).then_some((a, b, both))
    });
    let Some((a, b, mut whole)) = pair else { return "refused\tno pair".into() };
    // The solid to change, and the others. A third is put before the two that touch.
    let mut solids = vec![a, b];
    if three {
        let third = (0..1000).find_map(|_| {
            let c = beside(d, solids.last()?)?;
            let all = join(&c, &whole).ok()?;
            (all.solid_count() == Ok(3)).then_some((c, all))
        });
        let Some((c, all)) = third else { return "refused\tno third".into() };
        solids.insert(0, c);
        solids.swap(0, 2);
        whole = all;
    }
    let sum: f64 = solids.iter().map(volume).sum();
    if (volume(&whole) - sum).abs() > 1e-6 * sum {
        return format!("WRONG\tthe solids together hold {} for {sum}", volume(&whole));
    }
    let Some(picked) = solids.first() else { return "refused\tno solid".into() };
    let seen = match picked.display(0.01) {
        Ok(seen) => seen,
        Err(e) => return format!("refused\t{e}"),
    };
    let mut one_of = |n: usize| (d.roll(0.0, n as f64) as usize).min(n.saturating_sub(1));
    let edge = seen.wires.get(one_of(seen.wires.len())).and_then(|w| match w[..] {
        [p, q] => Some((p + q) * 0.5),
        _ => w.get(w.len() / 2).copied(),
    });
    let corner = |i: &u32| seen.positions.get(*i as usize).copied().unwrap_or(Vec3::ZERO);
    let face = seen.triangles.get(one_of(seen.triangles.len())).map(|t| t.iter().map(corner).fold(Vec3::ZERO, |a, b| a + b) * (1.0 / 3.0));
    let (edge, face): (Vec<Vec3>, Vec<Vec3>) = (edge.into_iter().collect(), face.into_iter().collect());
    let (mut right, mut wrong, mut refused, mut neither) = (0, Vec::new(), Vec::new(), 0);
    let mut hold = |what: &str, change: &dyn Fn(&Body, bool) -> Res, every: bool| {
        let whole = change(&whole, true).and_then(taken).map(|b| volume(&b));
        // Where they touch, another solid or several may be meant: the picked one is tried first.
        let all = (1_usize << solids.len()) - 1;
        let mut ways: Vec<usize> = if every { vec![all] } else { (1..=all).collect() };
        ways.sort_by_key(|w| w.count_ones());
        if whole.is_err() {
            ways.truncate(1);
        }
        let mut want = Vec::new();
        for way in ways {
            let made = solids.iter().enumerate().try_fold(None, |made: Option<Body>, (i, solid)| {
                let one = if way & (1 << i) != 0 { change(solid, !every || i == 0).and_then(taken)? } else { solid.transformed(&Mat4::IDENTITY)? };
                Ok::<_, SolidError>(Some(match made {
                    Some(made) => join(&made, &one)?,
                    None => one,
                }))
            });
            want.extend(made.ok().flatten().map(|b| volume(&b)).filter(|v| v.is_finite()));
            if want.last().is_some_and(|w| whole.as_ref().map_or(true, |v| (v - w).abs() <= 1e-6 * w)) {
                break;
            }
        }
        match whole {
            Ok(v) if want.last().is_some_and(|w| (v - w).abs() <= 1e-6 * w) => right += 1,
            Ok(v) => wrong.push(format!("{what}: {v} for {want:?}")),
            Err(_) if want.is_empty() => neither += 1,
            Err(e) => refused.push(format!("{what}: {e}")),
        }
    };
    if !edge.is_empty() {
        hold("fillet", &|b, _| fillet(b, &edge, 0.25), false);
        hold("chamfer", &|b, _| chamfer(b, &edge, 0.25), false);
    }
    hold("face out", &|b, _| offset_faces(b, &face, 0.25), false);
    hold("face in", &|b, _| offset_faces(b, &face, -0.25), false);
    hold("shell", &|b, _| shell(b, &[], 0.2), true);
    hold("open shell", &|b, picked| shell(b, if picked { &face } else { &[] }, 0.2), true);
    held(&whole, right, neither, &wrong, &refused)
}

/// What came of a body that was held against its solids.
fn held(whole: &Body, right: usize, neither: usize, wrong: &[String], refused: &[String]) -> String {
    let state = if wrong.is_empty() { "ok" } else { "WRONG" };
    let counts = format!("{right} right {} refused {neither} refused either way {} wrong", refused.len(), wrong.len());
    let said: Vec<String> = wrong.iter().chain(refused).cloned().collect();
    format!("{state}\t{counts}\t{:.9e}\t{} faces\t{}", volume(whole), whole.face_count(), said.join(" | "))
}

/// Two solids drawn on a grid as one body, which touch or lie `apart`, and a third that meets them: joined,
/// cut either way round, and what they have in common. Each is held against the two solids by themselves.
fn several(d: &mut Dice, apart: bool) -> String {
    let pair = (0..1000).find_map(|_| {
        let a = taken(snapped(d).ok()?).ok()?;
        let b = if apart { taken(snapped(d).ok()?).ok()? } else { beside(d, &a)? };
        let both = kept(left(&a, &b, BoolOp::Union).ok()?).ok()?;
        (both.solid_count() == Ok(2)).then_some((a, b, both))
    });
    let Some((a, b, both)) = pair else { return "refused\tno pair".into() };
    let third = (0..1000).find_map(|_| taken(snapped(d).ok()?).ok().filter(|c| both.meets(c) == Ok(true)));
    let Some(tool) = third else { return "refused\tno third".into() };
    let holds = |x: &Body, y: &Body, op: BoolOp| left(x, y, op).map(|made| made.as_ref().map_or(0.0, volume));
    let common = match (holds(&a, &tool, BoolOp::Intersect), holds(&b, &tool, BoolOp::Intersect)) {
        (Ok(x), Ok(y)) => x + y,
        (Err(e), _) | (_, Err(e)) => return format!("refused\tone by one: {e}"),
    };
    let (all, alone) = (volume(&a) + volume(&b), volume(&tool));
    let (mut right, mut wrong, mut refused) = (0, Vec::new(), Vec::new());
    for (what, is, want) in [
        ("joined", holds(&both, &tool, BoolOp::Union), all + alone - common),
        ("cut", holds(&both, &tool, BoolOp::Subtract), all - common),
        ("in common", holds(&both, &tool, BoolOp::Intersect), common),
        ("cut by them", holds(&tool, &both, BoolOp::Subtract), alone - common),
    ] {
        match is {
            Ok(v) if (v - want).abs() <= 1e-6 * (all + alone) => right += 1,
            Ok(v) => wrong.push(format!("{what}: {v} for {want}")),
            Err(e) => refused.push(format!("{what}: {e}")),
        }
    }
    held(&both, right, 0, &wrong, &refused)
}

/// A body of a hundred cubes, `apart` or edge to edge: joined, saved as AutoCAD keeps it and read again, and a
/// rod cut out of it. Its time shows whether the work grows with the square of their number.
fn many_pieces(apart: bool) -> Res {
    let cubes = (0..100).map(|i| {
        let (row, place) = (f64::from(i / 10), f64::from(i % 10));
        let at = if apart { v3(place * 6.0, row * 6.0, 0.0) } else { v3((place * 2.0 + row % 2.0) * 4.0, row * 4.0, 0.0) };
        box_solid(at, at + v3(4.0, 4.0, 4.0))
    });
    let all = union(cubes.collect::<Result<_, _>>()?)?;
    let read = acis::read(acis::write_sat(&all)?.as_bytes())?.pop().ok_or_else(|| err("nothing was read"))?;
    let cut = kept(boolean(&read, &cylinder(v3(5.0, 5.0, -1.0), Vec3::Z, 2.5, 6.0)?, BoolOp::Subtract)?)?;
    match cut.solid_count()? {
        100 => Ok(cut),
        n => Err(err(&format!("{n} pieces are left of 100"))),
    }
}

/// A plate with 400 holes, their boxes `apart` or not.
fn many_holes(apart: bool) -> Res {
    let step = if apart { 10.0 } else { 6.5 };
    let holes = (0..400).map(|i| circle(10.0 + step * f64::from(i % 20) + f64::from(i / 20 % 2) * 3.25, 10.0 + step * f64::from(i / 20), 3.0, 1.0));
    let (w, h) = (20.0 * step + 20.0, 20.0 * step + 10.0);
    let outer = chain(&[(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)], 1.0);
    extrude(&Frame::xy(0.0), &Profile { outer, holes: holes.collect() }, 5.0, 0.0)?.pop().ok_or_else(|| err("there is no plate"))
}

/// A random box with a random set of its edges rounded or bevelled.
fn random_blend(d: &mut Dice) -> String {
    let size = v3(d.roll(5.0, 40.0), d.roll(5.0, 40.0), d.roll(5.0, 40.0));
    let small = size.x.min(size.y).min(size.z);
    let Ok(body) = box_solid(Vec3::ZERO, size) else { return "refused\tbox".into() };
    let mut edges = Vec::new();
    for axis in 0..3 {
        for corner in 0..4 {
            if d.roll(0.0, 1.0) < 0.4 {
                let (p, q) = (f64::from(corner % 2), f64::from(corner / 2));
                let at = [(0.5, p, q), (p, 0.5, q), (p, q, 0.5)].get(axis).copied().unwrap_or((0.5, 0.0, 0.0));
                edges.push(v3(at.0 * size.x, at.1 * size.y, at.2 * size.z));
            }
        }
    }
    let r = small * d.roll(0.02, 0.45);
    let made = if d.roll(0.0, 1.0) < 0.6 { fillet(&body, &edges, r) } else { chamfer(&body, &edges, r) };
    match made.and_then(taken) {
        Ok(b) => format!("ok\t{} edges\t{:.9e}\t{}", edges.len(), volume(&b), b.face_count()),
        Err(e) => format!("refused\t{} edges\t{e}", edges.len()),
    }
}

fn length(segs: &[Seg]) -> f64 {
    segs.iter()
        .map(|s| match *s {
            Seg::Line { a, b } => (b.x - a.x).hypot(b.y - a.y),
            Seg::Arc { radius, sweep, .. } => (radius * sweep).abs(),
            Seg::Curve(c) => c.start().dist(c.end()),
        })
        .sum()
}

/// The lines of the body's view from the front right and above: the length seen, hidden and undecided.
fn view_of(b: &Body) -> String {
    match project(&[b], v3(-1.0, 2.0, -1.5), Vec3::Z) {
        Err(e) => format!("no view: {e}"),
        Ok(v) => {
            let of = |seen| v.pieces.iter().filter(|p| p.seen == seen).map(|p| length(&p.segs)).sum::<f64>();
            format!("{:.6e} seen {:.6e} hidden {:.6e} unsure", of(Seen::Visible), of(Seen::Hidden), of(Seen::Uncertain))
        }
    }
}

fn section_of(b: &Body, middle: Vec3) -> String {
    let cut = Frame::from_normal(middle, v3(0.3, 0.2, 1.0)).and_then(|f| section(b, &f));
    cut.map_or_else(|e| format!("no section: {e}"), |s| format!("{} loops {:.6e}", s.len(), s.iter().map(|l| length(l)).sum::<f64>()))
}

fn through_step(b: &Body) -> Result<f64, SolidError> {
    let header = StepHeader {
        file_name: "a.stp".into(),
        time_stamp: "2026-01-01T00:00:00".into(),
        author: String::new(),
        organization: String::new(),
        program: "kernel_compare".into(),
    };
    let text = write_step(&[StepSolid { name: "a".into(), body: b, placement: Mat4::IDENTITY, colour: None, key: 0 }], 1.0, &header)?;
    Ok(read_step(&text)?.bodies.iter().map(|b| volume(&b.body)).sum())
}

/// The body as an AutoCAD drawing gets it: its volume read back from ACIS, and how many ACIS records of
/// each kind it takes (a circle written as a spline would show here).
fn through_acis(b: &Body) -> Result<String, SolidError> {
    let text = acis::write_sat(b)?;
    let back: f64 = acis::read(text.as_bytes())?.iter().map(volume).sum();
    let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
    for kind in text.lines().filter_map(|l| l.split(' ').next()).filter(|k| k.starts_with(|c: char| c.is_ascii_lowercase())) {
        *kinds.entry(kind).or_default() += 1;
    }
    let kinds: Vec<String> = kinds.iter().map(|(kind, n)| format!("{n} {kind}")).collect();
    Ok(format!("{back:.9e} {}", kinds.join(" ")))
}

/// One body's numbers, each set after its name.
fn facts(b: &Body) -> String {
    let m = match b.mass() {
        Ok(m) => m,
        Err(e) => return format!("no mass: {e}"),
    };
    let size = (m.max - m.min).len();
    let mesh =
        b.display(size / 500.0).map_or_else(|e| format!("no mesh: {e}"), |d| format!("{} wires {} triangles", d.wires.len(), d.triangles.len()));
    let again = b.encode().and_then(|e| Body::decode(&e)).map_or_else(|e| format!("{e}"), |b| format!("{:.9e}", volume(&b)));
    let step = through_step(b).map_or_else(|e| format!("{e}"), |v| format!("{v:.9e}"));
    let acis = through_acis(b).unwrap_or_else(|e| format!("{e}"));
    let solids = b.solid_count().map_or_else(|e| format!("{e}"), |n| n.to_string());
    let p = |v: Vec3| format!("{:.9e} {:.9e} {:.9e}", v.x, v.y, v.z);
    [
        format!("volume {:.9e}", m.volume),
        format!("area {:.9e}", m.area),
        format!("centre {}", p(m.centroid)),
        format!("from {} to {}", p(m.min), p(m.max)),
        format!("solids {solids}"),
        format!("faces {}", b.face_count()),
        format!("edges {}", b.edge_count()),
        format!("mesh {mesh}"),
        format!("view {}", view_of(b)),
        format!("section {}", section_of(b, (m.min + m.max) * 0.5)),
        format!("saved {again}"),
        format!("step {step}"),
        format!("acis {acis}"),
    ]
    .join("\t")
}

/// The longest one line may take. One that takes longer says so, and the rest goes on without it.
const LONGEST: Duration = Duration::from_secs(120);

/// Which lines this run makes: every `of`-th, from the `next`-th on.
struct Turns {
    next: usize,
    of: usize,
    /// Make only the lines whose names contain one of these (all, if there is none).
    only: Vec<String>,
}

impl Turns {
    fn new(part: Option<&String>, only: Vec<String>) -> Turns {
        let part = part.and_then(|p| p.split_once('/')).and_then(|(i, n)| Some((i.parse().ok()?, n.parse().ok()?)));
        let (next, of) = part.filter(|(i, n)| i < n).unwrap_or((0, 1));
        Turns { next, of, only }
    }

    /// Runs `f` if it is its turn, whatever happens in it, and prints its line and how long it took.
    fn line(&mut self, name: &str, f: impl FnOnce() -> String + Send + 'static) {
        if !self.only.is_empty() && !self.only.iter().any(|o| name.contains(o.as_str())) {
            return;
        }
        if self.next > 0 {
            self.next -= 1;
            return;
        }
        self.next = self.of - 1;
        let t = Instant::now();
        let (say, hear) = std::sync::mpsc::channel();
        let made = std::thread::Builder::new().stack_size(32 << 20).spawn(move || say.send(f()));
        let line = match made.map_or(Err(RecvTimeoutError::Disconnected), |_| hear.recv_timeout(LONGEST)) {
            Ok(line) => line,
            Err(RecvTimeoutError::Timeout) => "SLOW".into(),
            Err(RecvTimeoutError::Disconnected) => "PANIC".into(),
        };
        println!("{name}\t{line}\tms {}", t.elapsed().as_millis());
    }
}

fn measured(name: &str, out: Option<&Path>, make: Make, w: &Place) -> String {
    match make(w) {
        Err(e) => format!("refused: {e}"),
        Ok(b) => {
            if let (Some(dir), Ok(bytes)) = (out, b.encode()) {
                let _ = std::fs::write(dir.join(format!("{name}.body")), bytes);
            }
            facts(&b)
        }
    }
}

fn read_back(dir: &Path, mut turns: Turns) {
    let mut files: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
    files.sort();
    for f in files.into_iter().filter(|f| f.extension().is_some_and(|e| e == "body")) {
        let name = f.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        turns.line(&name, move || match std::fs::read(f).map_err(|e| err(&e.to_string())).and_then(|b| Body::decode(&b)) {
            Ok(b) => facts(&b),
            Err(e) => format!("refused: {e}"),
        });
    }
}

/// The lines of an earlier run by their names: what each says of its solid, and how long it took.
fn rows(text: &str) -> BTreeMap<&str, (Vec<&str>, u64)> {
    text.lines()
        .filter_map(|l| {
            let mut cells = l.split('\t');
            let name = cells.next()?;
            let (ms, facts): (Vec<&str>, Vec<&str>) = cells.partition(|c| c.starts_with("ms "));
            Some((name, (facts, ms.iter().filter_map(|m| m.get(3..)?.trim().parse::<u64>().ok()).sum())))
        })
        .collect()
}

/// A text's numbers, and its words with a mark where each number was.
fn numbers(text: &str) -> (Vec<f64>, Vec<&str>) {
    let mut found = Vec::new();
    let words = text.split(' ').map(|w| w.parse().map_or(w, |v| (found.push(v), "#").1)).collect();
    (found, words)
}

/// How much two texts that differ in their numbers alone differ, against the numbers or `size`,
/// whichever is larger. Infinity when their words differ.
fn gap(old: &str, new: &str, size: f64) -> f64 {
    let ((a, x), (b, y)) = (numbers(old), numbers(new));
    if x != y {
        return f64::INFINITY;
    }
    a.iter().zip(&b).filter(|(p, q)| p != q).map(|(p, q)| (p - q).abs() / p.abs().max(q.abs()).max(size)).fold(0.0, f64::max)
}

/// What a line is: a solid that was made, a refusal, a wrong result, a panic, none in time.
fn state(facts: &[&str]) -> &'static str {
    let first = facts.first().copied().unwrap_or_default();
    ["refused", "WRONG", "PANIC", "SLOW"].into_iter().find(|s| first.starts_with(s)).unwrap_or("made")
}

/// Says how the lines of two runs differ: the solids one makes and the other doesn't, then for each
/// fact how many solids it differs for by more than a part in 10⁹, and where the most.
fn diff(old: &str, new: &str) {
    let (old, new) = (rows(old), rows(new));
    let (mut same, mut close, mut differ) = (0, 0, 0);
    let mut turned: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut facts: BTreeMap<&str, Vec<(f64, String)>> = BTreeMap::new();
    let mut time = (0, 0);
    for (name, (a, ms)) in &old {
        let Some((b, now)) = new.get(name) else { continue };
        time = (time.0 + ms, time.1 + now);
        let (was, is) = (state(a), state(b));
        if was != is {
            let why = if is == "made" { a } else { b };
            turned.entry(format!("{was}, now {is}")).or_default().push(format!("{name}: {}", why.join(" ").chars().take(160).collect::<String>()));
            continue;
        }
        // Places are held against the solid's size: a centre at 0 has no digits of its own.
        let extent = a.iter().find(|f| f.starts_with("from ")).map(|f| numbers(f).0).unwrap_or_default();
        let size = extent.iter().take(3).zip(extent.iter().skip(3)).map(|(p, q)| (q - p).powi(2)).sum::<f64>().sqrt();
        let mut most: f64 = 0.0;
        for (x, y) in a.iter().zip(b) {
            let of = x.split(' ').next().filter(|w| w.parse::<f64>().is_err()).unwrap_or("number");
            let g = gap(x, y, if matches!(of, "from" | "centre") { size } else { 1e-12 });
            most = most.max(g);
            if g > 1e-9 {
                facts.entry(of).or_default().push((g, format!("{name}: {x} -> {y}")));
            }
        }
        if most == 0.0 {
            same += 1;
        } else if most <= 1e-9 {
            close += 1;
        } else {
            differ += 1;
        }
    }
    let shared = old.keys().filter(|k| new.contains_key(*k)).count();
    println!("{shared} solids in both runs ({} and {}), {} s and {} s", old.len(), new.len(), time.0 / 1000, time.1 / 1000);
    println!("{same} the same to the last digit, {close} within a part in 10^9, {differ} differ");
    for (what, list) in &turned {
        println!("{what}: {}", list.len());
        list.iter().take(40).for_each(|l| println!("   {l}"));
    }
    for (what, list) in &mut facts {
        list.sort_by(|p, q| q.0.total_cmp(&p.0));
        println!("{what}: {} differ, the most by {:.1e}", list.len(), list.first().map_or(0.0, |l| l.0));
        list.iter().take(8).for_each(|(_, l)| println!("   {}", l.chars().take(260).collect::<String>()));
    }
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut only = Vec::new();
    if let Some(i) = args.iter().position(|a| a == "--only") {
        only = args.drain(i..args.len().min(i + 2)).skip(1).flat_map(|a| a.split(',').map(String::from).collect::<Vec<_>>()).collect();
    }
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["--diff", old, new] => match (std::fs::read_to_string(old), std::fs::read_to_string(new)) {
            (Ok(old), Ok(new)) => diff(&old, &new),
            _ => println!("one of the two files can't be read"),
        },
        ["--read", dir, ..] => read_back(Path::new(dir), Turns::new(args.get(2), only)),
        _ => make_all(args.first().map(PathBuf::from), Turns::new(args.get(1), only)),
    }
}

fn make_all(out: Option<PathBuf>, mut turns: Turns) {
    if let Some(dir) = &out {
        let _ = std::fs::create_dir_all(dir);
    }
    let places =
        [("mm", 1.0, Vec3::ZERO), ("inch", 1.0 / 25.4, Vec3::ZERO), ("far", 1.0, v3(120_000.0, -340_000.0, 500.0)), ("large", 1000.0, Vec3::ZERO)];
    for (place, s, at) in places {
        for &(name, make) in MADE.iter().chain(CHANGED).chain(CARRIED) {
            let (name, out) = (format!("{name}.{place}"), out.clone());
            turns.line(&name.clone(), move || measured(&name, out.as_deref(), make, &Place { s, at }));
        }
    }
    let mut dice = Dice(20_261_225);
    for i in 0..200 {
        let mut d = Dice(dice.0 ^ i);
        dice.roll(0.0, 1.0);
        turns.line(&format!("random-boolean.{i}"), move || combined(d.body(), d.body()));
    }
    for i in 0..150 {
        let mut d = Dice(dice.0 ^ i);
        dice.roll(0.0, 1.0);
        turns.line(&format!("random-blend.{i}"), move || random_blend(&mut d));
    }
    for i in 0..400 {
        let mut d = Dice(dice.0 ^ i);
        dice.roll(0.0, 1.0);
        turns.line(&format!("snapped-boolean.{i}"), move || combined(snapped(&mut d), snapped(&mut d)));
    }
    for i in 0..100 {
        let mut d = Dice(dice.0 ^ i);
        dice.roll(0.0, 1.0);
        turns.line(&format!("built-up.{i}"), move || built_up(&mut d));
    }
    for i in 0..120 {
        let mut d = Dice(dice.0 ^ i);
        dice.roll(0.0, 1.0);
        turns.line(&format!("touching.{i}"), move || touching(&mut d, false));
    }
    for i in 0..60 {
        let mut d = Dice(dice.0 ^ i);
        dice.roll(0.0, 1.0);
        turns.line(&format!("trio.{i}"), move || touching(&mut d, true));
    }
    for i in 0..160 {
        let mut d = Dice(dice.0 ^ i);
        dice.roll(0.0, 1.0);
        turns.line(&format!("several.{i}"), move || several(&mut d, i % 4 == 3));
    }
    let many: [(&str, fn() -> Res); 4] = [
        ("pieces-apart", || many_pieces(true)),
        ("pieces-edge-to-edge", || many_pieces(false)),
        ("holes-apart", || many_holes(true)),
        ("holes-close", || many_holes(false)),
    ];
    for (name, make) in many {
        turns.line(&format!("many.{name}"), move || match make() {
            Ok(b) => format!("volume {:.9e}\t{} faces", volume(&b), b.face_count()),
            Err(e) => format!("refused: {e}"),
        });
    }
}
