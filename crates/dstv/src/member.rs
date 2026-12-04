// Copyright (c) 2026 DraftCraft Engineering Ventures {D.E.V.} and contributors.
// SPDX-License-Identifier: MIT OR Apache-2.0

//! A steel member made from an NC1 part: a plate, or a rolled profile (beam, channel, angle, tube,
//! tee, round bar) built as the plates of its faces.
//!
//! Every face the file describes (`v` the web or front, `o` the top flange, `u` the bottom flange
//! or an angle's other leg, `h` the back) carries its own outline (`AK`), cut-outs (`IK`) and holes
//! (`BO`) in its own coordinates: `x` along the member, `y` across the face. Each face is worked out
//! as a [`Plate`] of that face's thickness and placed where the section puts it. Joined, the face
//! plates are the member, with its copes, end cuts and holes where the file put them.
//!
//! The section is laid in the member's coordinates, in millimetres: `X` along the member from its
//! start, `Y` across it from the front (the `v` side) to the back, `Z` up from its underside. Holes
//! and contours are measured on the faces as the files measure them (checked on real parts: an
//! angle's holes are gauged from its heel, a web's from its underside):
//!
//! | code | section | faces |
//! |---|---|---|
//! | `B`, `BL`, `PL`, `FL` | plate, lying flat | `v` (and `h`): the plate |
//! | `I` | I or H beam, web in the middle | `v`/`h` web, `o` top flange, `u` bottom flange |
//! | `U` | channel, web at the front | `v`/`h` web, `o` and `u` flanges reaching back |
//! | `L` | angle, heel at the front underside | `v` the upright leg, `u` the lying leg |
//! | `M` | rectangular or square tube | `v` front, `h` back, `o` top, `u` bottom walls |
//! | `T` | tee, stem down | `v`/`h` stem, `o` flange |
//! | `RU`, `RO` | round bar, round tube | the length only |
//!
//! Root fillets and tube corner radii are not built (the corners are square) and are reported.

use crate::nc1::{Nc1Face, Nc1Header, Nc1Part};
use crate::plate::{Loss, Plate, Severity};

/// The longest member built (mm): 200 m.
pub const MAX_LENGTH: f64 = 200_000.0;
/// The largest section dimension taken (mm).
pub const MAX_SECTION: f64 = 5_000.0;

/// What kind of section the part is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Plate,
    I,
    Channel,
    Angle,
    Tube,
    Tee,
    RoundBar,
    RoundTube,
}

impl Section {
    /// The section a profile code names, if it is one DraftCraft builds.
    pub fn of_code(code: &str) -> Option<Section> {
        Some(match code.trim().to_ascii_uppercase().as_str() {
            "" | "B" | "BL" | "PL" | "FL" => Section::Plate,
            "I" => Section::I,
            "U" => Section::Channel,
            "L" => Section::Angle,
            "M" => Section::Tube,
            "T" => Section::Tee,
            "RU" => Section::RoundBar,
            "RO" => Section::RoundTube,
            _ => return None,
        })
    }

    /// The section's name, for notes.
    pub fn name(self) -> &'static str {
        match self {
            Section::Plate => "plate",
            Section::I => "beam",
            Section::Channel => "channel",
            Section::Angle => "angle",
            Section::Tube => "tube",
            Section::Tee => "tee",
            Section::RoundBar => "round bar",
            Section::RoundTube => "round tube",
        }
    }
}

/// One face of a member, worked out as a plate, and where it lies: its point `(x, y)` is
/// `origin + x·ax + y·ay` (mm), and the plate's material runs from there along `ax × ay` for the
/// plate's thickness.
#[derive(Debug)]
pub struct FacePlate {
    pub face: Nc1Face,
    pub plate: Plate,
    pub origin: [f64; 3],
    pub ax: [f64; 3],
    pub ay: [f64; 3],
}

/// A whole member: the plates of its faces, or for a round section its diameters.
#[derive(Debug)]
pub struct Member {
    pub section: Section,
    pub length: f64,
    pub faces: Vec<FacePlate>,
    /// A round section: its outer diameter and, for a tube, its inner one (0 for a bar).
    pub round: Option<(f64, f64)>,
    /// The volume where the face plates overlap at the section's corners (mm³), counted once in
    /// the solid: the corner areas times the length.
    pub overlap: f64,
    pub losses: Vec<Loss>,
}

impl Member {
    /// The member's volume as built (mm³): its face plates' volumes less their overlaps at the
    /// corners where two faces meet, or its round section times its length. A face cut back at a
    /// corner (a cope) overlaps less, so the solid can be a little more than this.
    pub fn volume_hint(&self) -> f64 {
        if let Some((d, i)) = self.round {
            return std::f64::consts::PI / 4.0 * (d * d - i * i) * self.length;
        }
        self.faces.iter().map(|f| f.plate.volume()).sum::<f64>() - self.overlap
    }
}

const X: [f64; 3] = [1.0, 0.0, 0.0];
const Y: [f64; 3] = [0.0, 1.0, 0.0];
const Z: [f64; 3] = [0.0, 0.0, 1.0];

fn size(n: &Option<crate::nc1::Nc1Num>) -> Option<f64> {
    n.as_ref().map(|n| n.value).filter(|v| v.is_finite() && *v > 0.0 && *v <= MAX_SECTION)
}

fn loss(severity: Severity, title: &'static str, subject: impl Into<String>, message: impl Into<String>, code: &'static str) -> Loss {
    Loss { severity, title, subject: subject.into(), message: message.into(), code }
}

fn face_name(f: Nc1Face) -> &'static str {
    match f {
        Nc1Face::Front => "v",
        Nc1Face::Under => "u",
        Nc1Face::Over => "o",
        Nc1Face::Behind => "h",
    }
}

/// The part's own blocks for one face (the web takes `v` and `h`), as a plate part: its contours
/// and holes moved onto the plate's front face, and a header that makes the face's rectangle when
/// the file has no outline for it.
fn face_part(part: &Nc1Part, faces: &[Nc1Face], length: f64, width: f64, thickness: f64) -> Nc1Part {
    let on = |f: Option<Nc1Face>| faces.contains(&f.unwrap_or(Nc1Face::Front));
    let to_front = |mut c: crate::nc1::Nc1Contour| {
        for p in &mut c.points {
            p.face = Some(Nc1Face::Front);
        }
        c
    };
    let num = |v: f64| Some(crate::nc1::Nc1Num { value: v, suffix: String::new() });
    let header = Nc1Header {
        code: "B".into(),
        length: num(length),
        height: num(width),
        flange_thickness: num(thickness),
        web_thickness: num(thickness),
        ..Nc1Header::default()
    };
    Nc1Part {
        header,
        holes: part
            .holes
            .iter()
            .filter(|h| on(h.face))
            .cloned()
            .map(|mut h| {
                h.face = Some(Nc1Face::Front);
                h
            })
            .collect(),
        outlines: part.outlines.iter().filter(|c| on(c.points.first().and_then(|p| p.face))).cloned().map(to_front).collect(),
        cutouts: part.cutouts.iter().filter(|c| on(c.points.first().and_then(|p| p.face))).cloned().map(to_front).collect(),
        ..Nc1Part::default()
    }
}

/// The member an NC1 part describes. `thickness` replaces a plate's thickness (plates only).
/// `small_bevel` takes edges whose bevel angles are all no steeper than it (degrees) as square.
pub fn member(part: &Nc1Part, thickness: Option<f64>, small_bevel: Option<f64>) -> Result<Member, String> {
    let h = &part.header;
    let Some(section) = Section::of_code(&h.code) else {
        return Err(format!(
            "the profile code `{}` ({}) is not one DraftCraft builds yet (plates B, beams I, channels U, angles L, tubes M, tees T, round bars RU and round tubes RO)",
            h.code.trim(),
            h.profile.trim()
        ));
    };
    if section == Section::Plate {
        let plate = Plate::new_with(part, thickness, small_bevel)?;
        let (w, l) = crate::plate::plate_extent(&plate.outline);
        let mut m = Member { section, length: w.max(l), faces: Vec::new(), round: None, overlap: 0.0, losses: plate.losses.clone() };
        m.faces.push(FacePlate { face: Nc1Face::Front, plate, origin: [0.0; 3], ax: X, ay: Y });
        return Ok(m);
    }
    // The length has its own limit: a member is often longer than any section is deep.
    let length = h
        .length
        .as_ref()
        .map(|n| n.value)
        .filter(|l| l.is_finite() && *l > 0.0 && *l <= MAX_LENGTH)
        .ok_or("the profile has no usable length (more than 0, at most 200 m)")?;
    let height = size(&h.height).ok_or("the profile has no usable height")?;
    let width = size(&h.flange_width);
    let tf = size(&h.flange_thickness);
    let tw = size(&h.web_thickness);
    let mut losses = Vec::new();
    let mut faces = Vec::new();
    let mut round = None;
    let mut corners = 0.0;
    // Each face: which faces' blocks it takes, its width across, thickness, and placement.
    let mut add =
        |faces_of: &[Nc1Face], across: f64, t: f64, origin: [f64; 3], ax: [f64; 3], ay: [f64; 3], losses: &mut Vec<Loss>| -> Result<(), String> {
            if !(t > 0.0 && t <= across + 1e-9) {
                return Err(format!("the {} face is thicker than it is wide", face_name(faces_of.first().copied().unwrap_or(Nc1Face::Front))));
            }
            let fp = face_part(part, faces_of, length, across, t);
            let face = faces_of.first().copied().unwrap_or(Nc1Face::Front);
            let plate = Plate::new_with(&fp, Some(t), small_bevel).map_err(|e| format!("face {}: {e}", face_name(face)))?;
            for mut l in plate.losses.iter().cloned() {
                l.subject = format!("face {}: {}", face_name(face), l.subject);
                losses.push(l);
            }
            faces.push(FacePlate { face, plate, origin, ax, ay });
            Ok(())
        };
    use Nc1Face::{Behind, Front, Over, Under};
    match section {
        Section::Plate => {}
        Section::I | Section::Tee => {
            let b = width.ok_or("the profile has no flange width")?;
            let (tw, tf) = (tw.ok_or("the profile has no web thickness")?, tf.ok_or("the profile has no flange thickness")?);
            let mid = b / 2.0;
            add(&[Front, Behind], height, tw, [0.0, mid + tw / 2.0, 0.0], X, Z, &mut losses)?;
            add(&[Over], b, tf, [0.0, 0.0, height - tf], X, Y, &mut losses)?;
            corners = tw * tf;
            if section == Section::I {
                add(&[Under], b, tf, [0.0; 3], X, Y, &mut losses)?;
                corners *= 2.0;
            }
        }
        Section::Channel => {
            let b = width.ok_or("the profile has no flange width")?;
            let (tw, tf) = (tw.ok_or("the profile has no web thickness")?, tf.ok_or("the profile has no flange thickness")?);
            add(&[Front, Behind], height, tw, [0.0, tw, 0.0], X, Z, &mut losses)?;
            add(&[Over], b, tf, [0.0, 0.0, height - tf], X, Y, &mut losses)?;
            add(&[Under], b, tf, [0.0; 3], X, Y, &mut losses)?;
            corners = 2.0 * tw * tf;
        }
        Section::Angle => {
            let b = width.unwrap_or(height);
            let t = tw.or(tf).ok_or("the angle has no thickness")?;
            let tu = tf.unwrap_or(t);
            add(&[Front, Behind], height, t, [0.0, t, 0.0], X, Z, &mut losses)?;
            add(&[Under, Over], b, tu, [0.0; 3], X, Y, &mut losses)?;
            corners = t * tu;
        }
        Section::Tube => {
            let b = width.unwrap_or(height);
            let t = tw.or(tf).ok_or("the tube has no wall thickness")?;
            if 2.0 * t >= b.min(height) {
                return Err("the tube's walls are thicker than half its size".into());
            }
            add(&[Front], height, t, [0.0, t, 0.0], X, Z, &mut losses)?;
            add(&[Behind], height, t, [0.0, b, 0.0], X, Z, &mut losses)?;
            add(&[Over], b, t, [0.0, 0.0, height - t], X, Y, &mut losses)?;
            add(&[Under], b, t, [0.0; 3], X, Y, &mut losses)?;
            corners = 4.0 * t * t;
        }
        Section::RoundBar | Section::RoundTube => {
            let inner = if section == Section::RoundTube {
                let t = tw.or(tf).ok_or("the tube has no wall thickness")?;
                if 2.0 * t >= height {
                    return Err("the tube's wall is thicker than its radius".into());
                }
                height - 2.0 * t
            } else {
                0.0
            };
            round = Some((height, inner));
            let (holes, contours) = (part.holes.len(), part.outlines.len() + part.cutouts.len());
            if holes > 0 || contours > 0 {
                losses.push(loss(
                    Severity::Dropped,
                    "Holes and contours of a round section left out",
                    format!("{holes} hole(s), {contours} contour(s)"),
                    "A round bar or tube is built as its length; its holes and contours are not cut yet.",
                    "nc1.round-features",
                ));
            }
        }
    }
    if size(&h.radius).is_some() && !matches!(section, Section::RoundBar | Section::RoundTube) {
        losses.push(loss(
            Severity::Degraded,
            "Root and corner radii built square",
            format!("radius {}", h.radius.as_ref().map_or(0.0, |r| r.value)),
            "The section's root fillets (or a tube's corner radii) are not built: its inside corners are square.",
            "nc1.section-radius",
        ));
    }
    // Blocks no face takes: holes on a face the section has not.
    let taken: &[Nc1Face] = match section {
        Section::I | Section::Channel | Section::Tube => &[Front, Behind, Over, Under],
        Section::Angle => &[Front, Behind, Under, Over],
        Section::Tee => &[Front, Behind, Over],
        _ => &[Front, Behind, Over, Under],
    };
    let stray = part.holes.iter().filter(|h| !taken.contains(&h.face.unwrap_or(Front))).count();
    if stray > 0 {
        losses.push(loss(
            Severity::Dropped,
            "Holes on a face the section has not",
            format!("{stray} hole(s)"),
            format!("A {} has no such face; those holes were left out.", section.name()),
            "nc1.hole-face",
        ));
    }
    for n in &part.notes {
        losses.push(loss(Severity::Info, "Lines of the file that were skipped", n.clone(), n.clone(), "nc1.note"));
    }
    for b in &part.other {
        losses.push(loss(
            Severity::Info,
            "Parts of the file kept as text",
            b.code.clone(),
            "This block is kept in the drawing's read notes.",
            "nc1.kept-block",
        ));
    }
    Ok(Member { section, length, faces, round, overlap: corners * length, losses })
}

#[cfg(test)]
#[path = "member_tests.rs"]
mod tests;
