# DraftCraft 3D roadmap

The record of DraftCraft's 3D work: what is built, what is left, and how to pick it up. **Update it with
every 3D pull request**: add the PR to the log, move finished items out of "Left to build", and change
"Where we are" if it moved.

- The full to-do list compared with AutoCAD is in `handoff.md` (sections A–I); this file is the summary
  and the running log. How the 3D code works: `docs/solids.md`. The rules: `AGENTS.md` (they outrank both).
- Last updated: 5 Dec 2026, after PR #106.

## Where we are

- **Released:** 3D shipped in **v3.0.0** (PR #103). Solids are on in the desktop builds (macOS, Windows,
  Linux); the web build stays 2D.
- **Branch model:** the `3D` branch came back to `main` in PR #100. 3D fixes now go to `main` through
  draft pull requests, one per fix, merged by the owner in ascending number. Each new branch starts on top
  of the previous open PR so they merge cleanly in order.
- **Kernel:** solidcore, pinned at `ffcd96e` (`Cargo.toml`). Only `crates/solid` names it
  (`cargo xtask layers`).
- **Test sets** (customer files, kept outside the repository; only counts go in reports):
  - DSTV NC1: 705 of 705 in one set; 13,555 of 13,575 in the large set.
  - STEP: **118 of 159** open (75 before PR #105).

## Finished

**Kernel and document**
- `crates/solid` wraps the kernel; `EntityKind::Solid3d` stores the exact body, a placement, a display look,
  face/edge counts and volume. MOVE, ROTATE, SCALE and MIRROR change only the placement.

**Commands** (`crates/engine/src/cmd/solids/*`, each with a JSON form, interactive prompts and tests)
- Primitives: BOX, WEDGE, CYLINDER, CONE, SPHERE, TORUS.
- From profiles: EXTRUDE (with taper), REVOLVE, SWEEP, LOFT, PRESSPULL.
- Booleans and edits: UNION, SUBTRACT, INTERSECT, SLICE, FILLETEDGE, CHAMFEREDGE, SOLIDEDIT Shell.
- Analysis and drawings: MASSPROP, INTERFERE, SECTION, FLATSHOT.
- 3D transforms: 3DMOVE, 3DROTATE, 3DSCALE, MIRROR3D, 3DALIGN, 3DARRAY; 3D points in LINE, CIRCLE, ARC,
  PLINE, COPY, MOVE.
- 3D view: VPOINT and presets, 3DORBIT, PLAN, the ViewCube, visual styles (VSCURRENT), 3D object snaps
  (3DOSNAP, F4), ZOOM Extents fits a 3D view.

**Files**
- AutoCAD 3DSOLID and BODY in DWG and DXF: SAT read and written; SAB read (DWG 2004–2010 and 2013+);
  a moved AutoCAD solid keeps AutoCAD's own geometry (only its transform changes).
- STEP: OPEN, IMPORT and export with assemblies, colours and units; spline edges on spline faces traced;
  solids whose edges miss their corners by a few microns healed instead of refused.
- DSTV NC1 steel parts: open and insert as solids; plates with many holes built in one pass.

## Log of 3D pull requests

| PR | What it did |
|---|---|
| #86 | DSTV NC1 reading |
| #87 | A moved AutoCAD solid keeps AutoCAD's ACIS (SAT, then SAB) |
| #93, #94, #95 | 3D commits brought up to date with main |
| #99 | NC1 and STEP in DraftCraft 3D |
| #101 | Review fixes for the 3D merge (findings, translations, attribution, nits) |
| #100 | `3D` branch merged into main |
| #102 | LOFT lines up its sections (no twist); ZOOM Extents fits a 3D view |
| #103 | Version 3.0.0 |
| #104 | NC1 plates with many holes open about five times faster (one `union_all` pass) |
| #105 | STEP: pcurves traced for spline edges on spline faces (75 → 92 files open) |
| #106 | STEP: solids healed when the kernel's healing build refuses them; errors say why (92 → 118) |

## Left to build

In order of priority. Letters refer to `handoff.md` section 3.

**1. File compatibility (the owner's first requirement)**
- **A1: LOFT and SWEEP solids with NURBS faces don't open in AutoCAD** (error 75004). Diagnosis in
  `handoff.md` A1: put pcurves on the edge's parameter, write the real fit tolerance, remove C0 knots,
  write the seam as an intcurve parcur and closed-edge pcurves as periodic, check the SAB tail. Needs an
  AutoCAD check.
- **STEP files still refused (41 of 159):**
  - 27: the kernel's heal changes the topology and the gaps are wider than 0.01 mm, or the check fails.
  - 12: a given pcurve's knots end up out of order inside the kernel (not caught by checking the file's
    pcurve; the reorder happens in remapping or reversal).
  - 2: other pcurve failures.
  - Re-reading our own written copy works for only 4 of the 26 files #106 added.
- A1b transparency in DWG 2000; A3 SOLIDEDIT on multi-lump solids; A4 writing mirrored transforms;
  A5 ACIS geometry still refused (conical helix, some pcurves); A6 regions off the XY plane;
  A7 BODY check in AutoCAD; A8 solid history; A9 face colours and materials; A10 surface entities;
  A11 MESH; A12 text and hatches in the 3D view; A13 IGES and STL; A14 solids in the round-trip report.

**2. Modelling commands (B)**
- POLYSOLID, PYRAMID, THICKEN, HELIX as a SWEEP path.
- Missing options: EXTRUDE (Direction, Path, Mode), REVOLVE (object axis, start angle, Mode), SLICE
  (Surface, Object), FILLETEDGE/CHAMFEREDGE (Chain, Loop), SOLIDEDIT (everything but Shell), IMPRINT,
  OFFSETEDGE, CONVTOSOLID/SURFACE/MESH/NURBS, MASSPROP to `.mpr`.

**3. Working in 3D (C, D, E)**
- UCS command and tilted UCS (deferred to 3.1; a tilted UCS still draws in the World UCS), Dynamic UCS.
- Point input on faces in the 3D view; perspective; several 3D viewports; window/crossing selection in 3D.
- Sub-object selection (Ctrl+click), grips and Properties for solids, gizmo editing, LIST in 3D.
- Text, mtext and hatches in 3D transforms; arrays with levels.

**4. Drawings from the model (F):** SECTIONPLANE, LIVESECTION, SOLVIEW/SOLDRAW/SOLPROF, VIEWBASE family,
HIDE and shade plot.

**5. Visualization (G):** visual style manager, materials, lights, RENDER, a GPU path for large models.

**6. Surfaces and meshes (H):** surface and mesh commands, legacy surfaces, the Surface and Mesh ribbon tabs.

**7. Platform (I):** solids in the browser build (needs panic-free kernel on wasm), fuzzing the ACIS reader.

## How to pick this up

- Worktree and build: any checkout of `main`; `cargo xtask ci --solids` before every commit (8 steps).
- STEP and NC1 corpus runners: `cargo build -p draftcraft-io --features solids --example nc1_corpus
  --example step_corpus`, then `target/debug/examples/step_corpus DIR` (one JSON line per file).
- Every user-visible change: a CHANGELOG line under `## Unreleased`, translations for new strings, tests.
- Draft PR into `main`; the owner merges. Then update this file.
