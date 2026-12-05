# Riviera's DSTV NC1 crate (reference copy)

**Status (2026-12-04):** a reference copy for review, on branch `claude/riviera-dstv-reference`. It is
not in the workspace, not built by `cargo xtask ci`, and not shipped. Do not merge it before the
licence confirmation below. Where DSTV work lands is already decided in `docs/dstv.md` (the `3D`
branch); this branch is cut from `main` only so nothing here touches that work.

## What it is

- **Source:** the crate `riviera-dstv` (`clients/dstv`) of BIM Riviera by Rational Boxes,
  <https://github.com/Rational-Boxes/BIM_Riviera>. Copied from the fork `withshalom/BIM_Riviera` at
  commit `ad14764` (2026-11-16). The fork was not compared with the upstream, so it may lag it.
- **Files:** `third_party/riviera-dstv/src/lib.rs` (371 lines) and `LICENSE`, byte for byte.
  - `lib.rs` sha256 `5b37318b30729c09dd35a54025c4a3779ab3666ac04286c9784c08741f32675f`
  - `LICENSE` sha256 `2d073ff98f67944ce478180600fb968db6d937f7780a67ce699c103180bb005d`
  - `Cargo.toml` is ours: his inherits version, lints and rust-version from the Riviera workspace.
- **API:** `Piece`, `Hole`, `Contour`, `ProfileCode`, `Face`, `write(&Piece) -> String`,
  `parse(&str) -> Result<Piece, ParseError>`. No dependencies. DSTV 7th edition (1998). By its own
  description it writes pieces and reads back the parts it writes (header, `BO`, `AK`, `IK`), and
  knows nothing about any model.
- **Tests:** its 3 tests pass (`cargo test --offline` in `third_party/riviera-dstv`).

## Licence

- MIT, `Copyright (c) 2026 Riviera contributors`, with `SPDX-License-Identifier: MIT` in the source
  and an MIT `LICENSE` in the crate folder. His README says `clients/` (DSTV included) is MIT and that
  the app uses the MIT `riviera-dstv` crate for NC1 export.
- **Gap to close:** his `design_documents/TECH_STACK.md` §4.0 lists only `schemas/rxd`,
  `schemas/rsp` + `clients/rsp`, and `schemas/compute` + `clients/compute` as MIT exceptions and
  says everything else is GPL-3.0-or-later. `clients/dstv` is not named there. The file-level grant
  is clear; ask him to confirm in writing and add it to that table before DraftCraft depends on it.
  The same goes for his other `clients/*` crates if we ever want them.
- MIT is on DraftCraft's allowlist (`AGENTS.md`, Attribution). The notice is in `NOTICE`. There is no
  `ATTRIBUTION.md` row: that file is for non-code assets, and this code is unmodified.

## His contribution requirements

No `CONTRIBUTING`, CLA or DCO file exists in the fork. The rules are in his spec and tech-stack documents:

- **DCO plus a provenance statement:** contributions certify public-source provenance, with no vendor
  assets, text or file contents (`NFR-CR-001`, `Revit_Application_Specification.md`).
- **SPDX header on every file:** `GPL-3.0-or-later` everywhere except the MIT paths. CI enforces it
  (spec §12 describes the check for `schemas/rxd`). Changes to an MIT path are accepted under MIT.
- **Dependencies must be GPL-3.0 compatible** (`deny.toml`: MIT, Apache-2.0, BSD, ISC, Zlib, MPL-2.0,
  LGPL and GPL-3 are allowed).

Consequence for us: `AGENTS.md` forbids copying or even reading GPL/LGPL/AGPL source, so DraftCraft
should contribute to his MIT paths only (for example fixes to this crate), never to his GPL code.

## What we cannot take

- **The IFC layer.** `crates/riviera-ifc` is GPL-3.0-or-later and, by its own manifest, gives "native
  IFC model access through IfcOpenShell" over C++ FFI. IfcOpenShell is LGPL-3.0 (his `TECH_STACK.md`).
  It is not MIT, so there is no permissive IFC reader or writer here.
- **Everything else in `crates/` and `apps/`** is GPL-3.0-or-later (818 files carry that SPDX line).
- For all of Riviera except `clients/dstv`, only manifests, the README and design documents were read.
  No GPL source was read.

## For the coding session

- Compare with `crates/dstv/src/nc1.rs` (not done yet). Riviera's is a small writer with a round-trip
  reader; ours also builds plates and members.
- Against DraftCraft's rules (`AGENTS.md`, "Never crash"), the copy as it stands:
  - has `.expect("opened")` at `lib.rs:291`. It cannot fire, because an `AK`/`IK` block always pushes a
    contour first, but `clippy::expect_used` would reject it;
  - has no `#![deny(...)]` header;
  - not checked: caps on input-sized allocations, and handling of `NaN`/`inf` in numbers.
- Decide whether to depend on it, port ideas from it, or only keep it as a reference.
