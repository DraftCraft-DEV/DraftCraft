// Copyright (c) 2026 DraftCraft Engineering Ventures {D.E.V.} and contributors.
// SPDX-License-Identifier: MIT OR Apache-2.0

//! DSTV NC files (`.nc`, `.nc1`): the steel detailing exchange format that carries one plate or one
//! rolled profile (beam, channel, angle, tube, flat) with its holes, contours and markings.
//!
//! - [`nc1`]: the reader and the writer, text to values and back. A part read and written reads
//!   again as the same part. The same code as D.E.V.'s NC1 plugins for SolidCraft.
//! - [`header`]: a file with some of its header fields changed, the rest byte for byte.
//! - [`plate`]: a plate worked out from a part: outline, cut-outs, slots, holes, thickness, and
//!   what could not be carried over ([`plate::Loss`]).
//! - [`member`]: a whole member, a plate or a rolled profile built as the plates of its faces.
//!
//! Nothing here makes a solid: `draftcraft-io` turns a [`member::Member`] into a drawing (2D) or
//! a 3D solid (with the `solids` feature). Input is hostile: sizes, line counts and lists are
//! capped, and nothing read from a file indexes or allocates unchecked.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

pub mod header;
pub mod marks;
pub mod member;
pub mod nc1;
pub mod plate;

pub use header::with_header;
pub use marks::{MarkPath, MarkText, Marks, PathKind, marks};
pub use member::{FacePlate, Member, Section, member};
pub use nc1::{MAX_NC1_BYTES, Nc1Face, Nc1Part, read_nc1, read_nc1_bytes, write_nc1};
pub use plate::{Corner, Loss, Plate, Severity};

/// Whether a file name is a DSTV NC file's (`.nc1`, or `.nc` holding an `ST` block).
pub fn is_nc1_name(name: &str) -> bool {
    let ext = std::path::Path::new(name).extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    ext == "nc1"
}

/// Whether bytes look like a DSTV NC file: comments (`**`) and blank lines, then an `ST` block.
pub fn looks_like_nc1(bytes: &[u8]) -> bool {
    let head = bytes.get(..bytes.len().min(4096)).unwrap_or_default();
    let text = String::from_utf8_lossy(head);
    text.trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with("**"))
        .is_some_and(|l| l == "ST" || l.starts_with("ST ") || l.starts_with("ST\t"))
}
