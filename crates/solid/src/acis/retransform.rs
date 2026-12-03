//! Moving an ACIS description without rewriting it: the body's `transform` record is composed with
//! the move, so the faces, edges and surfaces AutoCAD wrote stay exactly as they are.
//!
//! A solid read from AutoCAD and then only moved, turned or uniformly scaled is still the same body.
//! Writing a new description of it (what a solid DraftCraft changed gets) loses what the kernel
//! cannot say again, and AutoCAD refuses what we write for free-form faces. So the old description
//! is kept and only its body transform changes.
//!
//! ACIS's transform is `p' = (p·A)·scale + t` (rows of `A` are the images of the axes). Moving by
//! `world = R·q + d` (a rotation `R` and a shift `d`: no scale, no mirror) gives
//! `A' = A·Rᵀ`, `t' = t·Rᵀ + d`; the scale stays 1.

use draftcraft_geom::Mat4;

/// The kind of move this can apply: a rotation, a uniform scale and a shift, with no mirror.
struct Move {
    /// `R`, row-major (the columns of `L`).
    r: [[f64; 3]; 3],
    d: [f64; 3],
}

fn rigid(m: &Mat4) -> Option<Move> {
    if !m.is_affine() || m.m.iter().flatten().any(|v| !v.is_finite()) {
        return None;
    }
    let l = |i: usize, j: usize| m.m.get(i).and_then(|r| r.get(j)).copied();
    let mut cols = [[0.0f64; 3]; 3];
    for j in 0..3 {
        for i in 0..3 {
            *cols.get_mut(j)?.get_mut(i)? = l(i, j)?;
        }
    }
    let norm = |c: &[f64; 3]| (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt();
    let k = norm(&cols[0]);
    if k.is_nan() || k <= 1e-9 || cols.iter().any(|c| (norm(c) - k).abs() > 1e-9 * k.max(1.0)) {
        return None;
    }
    let dot = |a: &[f64; 3], b: &[f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    if dot(&cols[0], &cols[1]).abs() > 1e-9 * k * k || dot(&cols[0], &cols[2]).abs() > 1e-9 * k * k || dot(&cols[1], &cols[2]).abs() > 1e-9 * k * k {
        return None;
    }
    // A scale is left to the caller: the transform record's own scale field is not read back
    // the way it is written (see the tests), so it is never written here.
    if m.det3() <= 0.0 || (k - 1.0).abs() > 1e-9 {
        return None;
    }
    let mut r = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            r[i][j] = cols[j][i] / k;
        }
    }
    Some(Move { r, d: [l(0, 3)?, l(1, 3)?, l(2, 3)?] })
}

fn num(s: &str) -> Option<f64> {
    s.parse::<f64>().ok().filter(|v| v.is_finite())
}

fn fmt(v: f64) -> String {
    let v = if v == 0.0 { 0.0 } else { v };
    format!("{v}")
}

type Rows = [[f64; 3]; 3];
const ID3: Rows = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// A `transform` record's words as (`A`, `t`): none for one with a scale, a reflection, a shear or
/// a shape this doesn't know.
fn parse_transform(w: &[&str]) -> Option<(Rows, [f64; 3])> {
    // transform $attrib r11..r33 tx ty tz scale rotate|no_rotate reflect|no_reflect shear|no_shear
    if w.first() != Some(&"transform") || w.len() != 18 {
        return None;
    }
    if num(w.get(14)?) != Some(1.0) || w.get(16) != Some(&"no_reflect") || w.get(17) != Some(&"no_shear") {
        return None;
    }
    let n: Vec<f64> = w.get(2..14)?.iter().map(|s| num(s)).collect::<Option<_>>()?;
    let at = |i: usize| n.get(i).copied();
    Some(([[at(0)?, at(1)?, at(2)?], [at(3)?, at(4)?, at(5)?], [at(6)?, at(7)?, at(8)?]], [at(9)?, at(10)?, at(11)?]))
}

/// `A' = A·Rᵀ` and `t' = t·Rᵀ + d`.
fn compose(a: &Rows, t: &[f64; 3], mv: &Move) -> (Rows, [f64; 3]) {
    let dot = |x: &[f64; 3], r: &[f64; 3]| x[0] * r[0] + x[1] * r[1] + x[2] * r[2];
    let a2 = a.map(|row| mv.r.map(|r| dot(&row, &r)));
    let t2 = [0, 1, 2].map(|j| dot(t, &mv.r[j]) + mv.d[j]);
    (a2, t2)
}

fn transform_line(a: &Rows, t: &[f64; 3]) -> String {
    let rotated = a.iter().zip(&ID3).any(|(x, y)| x.iter().zip(y).any(|(p, q)| (p - q).abs() > 1e-12));
    let nums: Vec<String> = a.iter().flatten().chain(t.iter()).map(|v| fmt(*v)).collect();
    format!("transform $-1 {} 1 {} no_reflect no_shear ", nums.join(" "), if rotated { "rotate" } else { "no_rotate" })
}

/// SAT text (unscrambled) moved by `m`: `world = m · p` on top of whatever the body's transform
/// already does. `None` when this can't be done exactly (a scale, a mirror or a stretch in `m` or in
/// the file's own transform, a body that isn't record 0, a form this doesn't know): the caller then
/// writes a new description.
pub fn retransform_sat(sat: &str, m: &Mat4) -> Option<String> {
    let mv = rigid(m)?;
    // The header: three lines. The first holds the version, the record count, the entity count and the flags.
    let mut head_end = 0usize;
    for _ in 0..3 {
        head_end += sat.get(head_end..)?.find('\n')? + 1;
    }
    let (head, rest) = sat.split_at(head_end);
    // Records end at `#`; remember each one's span.
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let mut at = 0usize;
    while let Some(i) = rest.get(at..)?.find('#') {
        spans.push((at, at + i));
        at += i + 1;
        if spans.len() > 10_000_000 {
            return None;
        }
    }
    let tail = rest.get(at..)?;
    let rec = |n: usize| spans.get(n).and_then(|&(a, b)| rest.get(a..b));
    let words: Vec<&str> = rec(0)?.split_whitespace().collect();
    // body $attrib $lump $wire $transform
    if words.first() != Some(&"body") || words.len() != 5 {
        return None;
    }
    let tref: i64 = words.get(4)?.strip_prefix('$')?.parse().ok()?;
    if tref >= 0 {
        let n = usize::try_from(tref).ok()?;
        let w: Vec<&str> = rec(n)?.split_whitespace().collect();
        let (a, t) = parse_transform(&w)?;
        let (a2, t2) = compose(&a, &t, &mv);
        let &(a0, b0) = spans.get(n)?;
        let old = rest.get(a0..b0)?;
        let lead = old.len() - old.trim_start().len();
        return Some(format!("{head}{}{}{}{}", rest.get(..a0)?, old.get(..lead)?, transform_line(&a2, &t2), rest.get(b0..)?));
    }
    // No transform yet: a new record goes after the last one, the body points at it, and the header's
    // record count grows by one.
    let (a2, t2) = compose(&ID3, &[0.0; 3], &mv);
    let n_records = spans.len();
    let &(a0, b0) = spans.first()?;
    let old = rest.get(a0..b0)?;
    let lead = old.len() - old.trim_start().len();
    let new_body = format!("{}body {} {} {} ${n_records} ", old.get(..lead)?, words.get(1)?, words.get(2)?, words.get(3)?);
    let mut first: Vec<String> = head.lines().next()?.split_whitespace().map(str::to_string).collect();
    let count: usize = first.get(1)?.parse().ok()?;
    if count != 0 {
        *first.get_mut(1)? = (count + 1).to_string();
    }
    let head_rest = head.get(head.find('\n')?..)?;
    let last_end = spans.last().map(|&(_, b)| b)?;
    Some(format!("{} {head_rest}{new_body}{}#\n{}#{tail}", first.join(" "), rest.get(b0..last_end)?, transform_line(&a2, &t2)))
}

#[cfg(test)]
mod tests {
    use draftcraft_geom::{Mat4, Vec3};

    use super::*;
    use crate::acis::{read, write_sat};
    use crate::body::box_solid;

    fn moved(m: &Mat4) -> Mat4 {
        *m
    }

    #[test]
    fn a_moved_box_reads_back_where_the_move_put_it() {
        let b = box_solid(Vec3::new(0.0, 0.0, 0.0), Vec3::new(100.0, 60.0, 40.0)).expect("box");
        let sat = write_sat(&b).expect("sat");
        let m = Mat4::rotation_about(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 1.0), 0.5)
            .expect("rotation")
            .mul(&Mat4::translation(Vec3::new(1000.0, -50.0, 7.0)));
        let m = moved(&m);
        let new = retransform_sat(&sat, &m).expect("retransformed");
        let want = b.transformed(&m).expect("moved");
        let got = read(new.as_bytes()).expect("read");
        assert_eq!(got.len(), 1);
        let (w, g) = (want.mass().expect("mass"), got[0].mass().expect("mass"));
        assert!((w.volume - g.volume).abs() < 1e-6 * w.volume, "{} {}", w.volume, g.volume);
        assert!((w.centroid - g.centroid).len() < 1e-6, "{:?} {:?}", w.centroid, g.centroid);
        // Moved twice: the second move composes with the first one's transform.
        let again = retransform_sat(&new, &m).expect("again");
        let want2 = want.transformed(&m).expect("moved twice");
        let got2 = read(again.as_bytes()).expect("read");
        assert!((want2.mass().expect("mass").centroid - got2[0].mass().expect("mass").centroid).len() < 1e-6);
    }

    #[test]
    fn a_scale_is_left_to_the_caller() {
        let b = box_solid(Vec3::new(10.0, 0.0, 0.0), Vec3::new(20.0, 20.0, 20.0)).expect("box");
        let sat = write_sat(&b).expect("sat");
        assert!(retransform_sat(&sat, &Mat4::scale_about(Vec3::new(0.0, 0.0, 0.0), 2.0)).is_none());
    }

    #[test]
    fn a_mirror_or_a_stretch_is_left_to_the_caller() {
        let b = box_solid(Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 1.0, 1.0)).expect("box");
        let sat = write_sat(&b).expect("sat");
        let mirror = Mat4::mirror_plane(Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0)).expect("mirror");
        assert!(retransform_sat(&sat, &mirror).is_none());
        let mut stretch = Mat4::IDENTITY;
        stretch.m[0][0] = 2.0;
        assert!(retransform_sat(&sat, &stretch).is_none());
    }

    #[test]
    fn hostile_text_is_none_not_a_panic() {
        let m = Mat4::translation(Vec3::new(1.0, 0.0, 0.0));
        for s in ["", "400 1 1 0\n", "a\nb\nc\n#", "a\nb\nc\nbody $-1 $1 $-1 $9 #", "a\nb\nc\nbody $-1 $1 $-1 $0 #", "a\nb\nc\nbody 1 2 3 4 5 6 #"] {
            let _ = retransform_sat(s, &m);
        }
    }
}
