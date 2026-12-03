//! A reader for DSTV NC files (`.nc`, `.nc1`): the steel detailing exchange format that carries one
//! plate or one rolled profile (beam, channel, angle, tube, flat) with its holes, contours and markings.
//!
//! The reader is tolerant by design. A file is cut into blocks (`ST`, `BO`, `AK`, `IK`, `SI`, `EN`,
//! and the others the standard names); the blocks DraftCraft models become typed values and every
//! other block is kept as its text, so nothing in a file is lost and nothing unknown stops the read.
//! A number may carry letters after it (the standard uses them for references and flags); the letters
//! are kept in [`Num::suffix`] and the value is read from the digits in front of them.
//!
//! Input is hostile: the size of the text, its line count and every list are capped, and no value read
//! from a file indexes or allocates anything unchecked.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

mod parse;
#[cfg(test)]
mod tests;

pub use parse::{parse, parse_bytes};

/// The most text one file may hold.
pub const MAX_BYTES: usize = 64 * 1024 * 1024;
/// The most lines one file may hold.
pub const MAX_LINES: usize = 2_000_000;
/// The most holes, contour points or markings one part may hold, each.
pub const MAX_ITEMS: usize = 500_000;

/// Why a file could not be read.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum Error {
    #[error("the file is larger than {MAX_BYTES} bytes")]
    TooLarge,
    #[error("the file has more than {MAX_LINES} lines")]
    TooManyLines,
    #[error("the file has no ST block, so it is not a DSTV NC file")]
    NoStart,
}

/// A number as written in the file: its value and the letters after it, if any.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Num {
    pub value: f64,
    /// The letters that followed the digits (a reference or a flag), exactly as written.
    pub suffix: String,
}

/// The face of a profile a hole, contour or marking is on: `v` front (web, seen from the front), `u` under
/// (bottom flange), `o` over (top flange), `h` behind (web, seen from behind). Plates use `v` and `h`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    Front,
    Under,
    Over,
    Behind,
}

/// The header block: what the part is and its section.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Header {
    pub order: String,
    pub drawing: String,
    pub phase: String,
    pub piece: String,
    pub steel_grade: String,
    pub quantity: Option<Num>,
    pub profile: String,
    /// The profile code (`I`, `U`, `L`, `B` plate, `RU` round tube, `RO` rectangular tube, `M`, `SO`, `T`, `C`, ...).
    pub code: String,
    pub length: Option<Num>,
    pub height: Option<Num>,
    pub flange_width: Option<Num>,
    pub flange_thickness: Option<Num>,
    pub web_thickness: Option<Num>,
    pub radius: Option<Num>,
    /// Every field after the radius, in order, as written (weights, painting surface, end cuts).
    pub rest: Vec<String>,
}

/// A hole: where, how big, and the flags the file gave it.
#[derive(Debug, Clone, PartialEq)]
pub struct Hole {
    pub face: Option<Face>,
    pub x: Num,
    pub y: Num,
    pub diameter: Num,
    /// Every field after the diameter (depth, slot width and angle, ...), as written.
    pub rest: Vec<Num>,
}

/// One point of a contour: a corner, with the radius of the arc that leaves it when it has one.
#[derive(Debug, Clone, PartialEq)]
pub struct Point {
    pub face: Option<Face>,
    pub x: Num,
    pub y: Num,
    /// The arc radius to the next point (0 or absent for a straight segment).
    pub radius: Option<Num>,
    pub rest: Vec<Num>,
}

/// A contour: the outline (`AK`) or a cut-out (`IK`), as its points in order.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Contour {
    pub points: Vec<Point>,
}

/// A block the reader keeps as text (`SI` markings, `PU`/`KO`/`KA`, `SC`, `TO`, `UE`, `PR`, `KL`, `EX` and others).
#[derive(Debug, Clone, PartialEq)]
pub struct RawBlock {
    pub code: String,
    pub lines: Vec<String>,
}

/// One part, as the file describes it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Part {
    pub header: Header,
    pub holes: Vec<Hole>,
    /// Outlines (`AK`), each its own block.
    pub outlines: Vec<Contour>,
    /// Cut-outs (`IK`), each its own block.
    pub cutouts: Vec<Contour>,
    /// Every other block, in file order.
    pub other: Vec<RawBlock>,
    /// Things the reader noticed and did not stop for (a line it could not place, a list that hit its cap).
    pub notes: Vec<String>,
}
