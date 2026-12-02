# STEP-SUPPORT.md: STEP import and export for DraftCraft 3D

**Status:** phases 1 to 4 done (see "Status" below). **Branch:** `3D`, under the cargo feature `solids`.
**Handoff items:** A13 ("Exchange") in `handoff.md`; Task 8 in `3D-dev-state.MD`.
**Written:** 2 December 2026.

Read `AGENTS.md` first: its rules outrank this plan. Then read `docs/solids.md`, which explains how the 3D code works.

---

## Status (2 December 2026)

**Done, phases 1 to 4:** OPEN, IMPORT and EXPORT of STEP files, with assemblies, units and colours (`docs/solids.md`, "STEP files").

| Part | Where | Tests |
|---|---|---|
| Reader and writer | `crates/solid/src/step.rs` | 11 in `crates/solid/src/step/tests.rs` |
| Drawing ↔ STEP | `crates/io/src/step.rs`; `io::read` and `io::write` dispatch `.step` and `.stp` | 4 |
| IMPORT and EXPORT | `crates/engine/src/cmd/exchange.rs` | 5 in `crates/engine/tests/step_exchange.rs` |
| Open, Import and Export dialogs | `apps/draftcraft/src/main.rs`, with the labels in the 8 required languages | `save_dialog_offers_dwg_with_the_drawing_format_first` |

**Changed from the plan:**
- **Assemblies come in as placed solids, not block references.** Block references can't tilt out of the XY plane yet, so a STEP assembly would be placed wrongly as blocks. Each placed copy is a `Solid3d` with its full 3D placement, and copies of one body share the stored body, so nothing is lost and memory stays small. Assemblies become blocks once block references can tilt.
- **The writer uses `solidcore_step::write::product` as it is** (§2.1b). A body is written once per colour, since a STEP part has one colour, and placed for every copy.
- **Product names aren't kept on the solids yet.** That needs DraftCraft's own registered application for the data, or blocks (above). Without one, extended data would be saved under an application name the APPID table doesn't list.

**Still open:** product names on solids; per-face colours (A9); AP242 tessellated models (A11); STL; IGES; STEP in the browser (I1). Phase 5's AutoCAD checks need the owner: STEP → DWG of spline-faced parts depends on A1.

**CHANGELOG:** no line yet. STEP is behind `solids`, so the line comes when `solids` ships in release builds (I2): "Open, import and export STEP files (3D solids, assemblies and colours)."

## 1. Goal

DraftCraft 3D opens and saves **STEP** files (ISO 10303-21 "Part 21" text; application protocols AP203, AP214 and AP242), so that:

- **Solid models from other programs open as DraftCraft solids:** mechanical parts, equipment, fixtures and manufacturers' models from SolidWorks, Inventor, Fusion, SolidCraft and others. Their assemblies, placements, names and colours come with them.
- **DraftCraft solids can be sent to those programs as STEP.**
- **The work lays the ground for IFC later.** IFC uses the same Part 21 syntax and closely related solid geometry, so a robust Part 21 reader and writer, and the path from STEP solids to SolidCore bodies, carry over to a future BIM app. IFC's building meaning (storeys, walls, property sets) is **not** part of this plan.

**Out of scope:** IFC, PMI (product manufacturing information, the dimensions and tolerances stored in AP242), and editing the feature history of imported parts. STEP stores the shape, not how it was modelled.

## 2. What already exists

### 2.1 In DraftCraft (`3D` branch)

| Piece | Where | State |
|---|---|---|
| SolidCore kernel | `draftcraft-solid` (L0, the only crate allowed to name `solidcore*` and `cadmpeg*`); pinned `tangency-labs/solidcore` rev `ce5c6e9` | Working |
| `solidcore-step` | Workspace dependency of `draftcraft-solid` | **Already used**, by the ACIS translator |
| Part 21 parser | `solidcore_step::p21::parse` | Used in `crates/solid/src/acis/read.rs` |
| STEP topology reader | `solidcore_step::topology::read_solids_with` | Used in `acis/read.rs` |
| STEP geometry and entity writer | `solidcore_step::write::{GeomWriter, Writer}`, `write::product::Header` | Used in `acis/write.rs` |
| `Solid3d` entity, ACIS ↔ body | `crates/doc`, `crates/solid/src/acis/*`, `crates/io/src/solid_acis.rs` | Working; NURBS writing has a known AutoCAD problem (A1, see §6) |
| `import` and `export` commands | `crates/engine/src/cmd/exchange.rs` | `EXPORT_FORMATS = ["dxf", "dwg", "svg", "png", "pdf"]`; **no STEP** |

So DraftCraft already reads and writes STEP entities **internally**: its ACIS translator converts AutoCAD solids through STEP topology. What's missing is the **file level**: product and assembly structure, units, colours, repair of real-world files, the commands, and the user interface.

### 2.1b What `solidcore-step` already gives us (checked at the pinned `ce5c6e9`)

`solidcore-step` *is* SolidCraft's STEP crate, moved into SolidCore with its history ("Origin: SolidCraft's `crates/step` (MIT OR Apache-2.0)"). At the pinned revision it already has:

| API | Use |
|---|---|
| `p21::parse` | the exchange structure |
| `topology::read_solids(&ex)` | every solid in a file, with the crate's own face trimming (no ACIS-specific `Trims` needed) |
| `topology::read_solid(_as_sheets)`, `read_faces_with`, `roots`, `items`, `is_solid_item`, `is_body_item` | per-item reading, open shells as sheet bodies, the file's root items |
| `units::context`, `units::unit_factor`, `topology::tolerance` | a representation's units and tolerance |
| `write::product::products(&[ExportProduct], root, &Header)` | **whole AP242 files with assemblies** (child products with rigid 4×4 placements and occurrence names), body colours and per-face colours (`Colour`), in mm |
| `write::product::bodies`, `solidcore_bodies` | files of plain bodies |

So the **writer (phase 3) uses `write::product` as it is**. From SolidCraft's `step_in`, the part still to port is the **import-side product walk** (products, placements, colours, caps), the checks and repair, and the parallel conversion.

### 2.2 In SolidCraft, the reference implementation

`tangency-labs/solidcraft` (fork `withshalom/solidcraft`) is MIT OR Apache-2.0. Its brand and interface are licensed separately (`LICENSE-BRAND`): never copy its icons, theme, name or UI kit.

| Module | What it does | Size |
|---|---|---|
| `crates/kernel/src/step_in/` (`mod.rs`, `p21.rs`, `records.rs`, `parallel.rs`, `checks.rs`, `tessellated.rs`) | Reader "written from the public standards". Walks the product structure (products, shape representations, assemblies with placements, units, colours). Every count and nesting depth is capped. Anything unreadable becomes a warning where the rest of the file is usable. Converts solids in parallel. Reads AP242 tessellated triangles. | about 13,800 lines with tests |
| `crates/kernel/src/step_out.rs`, `route/exchange.rs` (`step_brep_with_forms`) | Writer from B-rep to STEP | — |
| `iges_in`, `iges_out.rs` | IGES, including `iges_to_step` | Later (§5, phase 6) |

**We port from it; we don't depend on it.** `step_in` uses SolidCraft's own `body`, `validation`, `measure` and `solidcraft_geom` types, and its kernel crate brings in `kernel-services`, `kernel-api`, `smlib` and `profile`, plus SolidCraft's own copy of SolidCore. Depending on it would put a second geometry and body model, and possibly a second SolidCore, into DraftCraft, and would break the rule that only `draftcraft-solid` names the kernel. Instead, port the logic we need into `draftcraft-solid`, adapted to DraftCraft's types, as we mirrored ArtCraft's DXF fix:
- credit it in the module docs, the commit message and the pull request: *"Adapted from SolidCraft (tangency-labs/solidcraft, MIT OR Apache-2.0), `crates/kernel/src/step_in`"*;
- confirm with the owner whether `NOTICE` needs a line for SolidCraft, per AGENTS.md "Attribution".

## 3. Architecture

```
crates/solid  (draftcraft-solid, L0)          the only crate that touches SolidCore
  step/mod.rs      read_step(bytes, Limits) -> StepModel { bodies, products, assemblies, units, colours, warnings }
                   write_step(&StepModel, Schema::Ap214 | Ap242) -> String
  step/products.rs product and assembly walk, placements, units, colours (ported from step_in)
  step/checks.rs   orientation and shell checks, repair, warnings (ported from step_in/checks.rs)
  step/limits.rs   caps: bytes, entities, depth, instances, faces, poles, degree
  step/tests.rs

crates/io  (L3)
  step.rs          StepModel <-> Drawing:
                   - each body becomes a Solid3d
                   - each assembly becomes a block definition; each occurrence a block insert with its placement
                   - names and colours become entity properties; layers by product (optional)
                   - units mapped to/from INSUNITS
  Format::Step     .step, .stp (and .stpz, zipped, if supported)

crates/engine  (L4)
  cmd/exchange.rs  "step" in IMPORT and EXPORT; JSON params (schema, units, assemblies as blocks or exploded,
                   selection only); read notes reported, never silent

apps / ui-egui  (L5)
  ribbon: Insert ▸ Import and Output ▸ Export get STEP; icons drawn in icons.rs
  draftcraft-cli convert part.step part.dwg and model.dwg model.step; MCP through the same commands
```

**Rules that apply:**
- Layering: only `draftcraft-solid` names `solidcore*`; nothing below L5 uses egui; `cargo xtask layers` must pass.
- The `solids` feature: everything STEP is behind it. Without it, builds, tests and the wasm check stay exactly as on `main`.
- Never crash: STEP files are hostile input. Use `get()`, checked arithmetic and capped allocations and loops, and bound assembly depth and shared sub-assembly expansion, since a shared part used twice at every level grows exponentially. Kernel errors become `SolidError` through the facade, and every crash fix gets a regression test.
- Everything is a command: STEP goes through `import` and `export`, so the ribbon, command line, scripts, CLI, control channel and MCP all reach it. Programmatic calls never open dialogs.
- Command names: before adding a dedicated command, observe AutoCAD 2027 black-box (its IMPORT and EXPORT formats, and whether it has a dedicated STEP command), and use the same names and prompt sequence. `ACISIN` and `ACISOUT` (SAT files) are a cheap extra on the existing translator: confirm their names the same way.

## 4. Branching, and the sync with `main`

1. **Sync first.** `main` is merged into `3D` in its own pull request, from branch `claude/sync-main-into-3d`. The `3D` branch was 130 commits behind `main` (last synced 18 November, `78d652e`). The sync brings in, among others:
   - the copy-free DXF reader (PR #72) and the R12 binary DXF reader, in the `crates/dxf` and `crates/io` code STEP's io layer sits beside;
   - the faster DWG preview, which fixes the out-of-memory failure on huge texts;
   - the AutoCAD-matching fit-point splines;
   - the clippy fix (`3760c3e`) that `cargo xtask ci` on `3D` needed.
2. **STEP on top.** The STEP work is developed on a branch stacked on the sync branch, and comes back to `3D` in its own pull request after the sync merges. It begins with this plan.
3. **The rest of 3D** goes on in the owner's own session.
4. **Merge-friendly changes:** keep STEP changes to new files where possible (`crates/solid/src/step/`, `crates/io/src/step.rs`), with small additions to `exchange.rs` and the ribbon.
5. **Gates for every commit:** `cargo xtask ci`, `cargo xtask ci --solids`, and `cargo check --target wasm32-unknown-unknown -p draftcraft-solid --features kernel`.

## 5. Phases

Each phase is its own pull request into `3D`, from a branch such as `feat/step-<phase>`. Every pull request: gates green, `docs/solids.md` updated, `handoff.md` items moved to "done".

### Phase 1: the reader core (single solids)
- `draftcraft-solid::step::read_step` for files holding one or more solids, using `p21::parse` and `topology::read_solids_with`, as `acis/read.rs` already does.
- **Units:** `SI_UNIT` and `CONVERSION_BASED_UNIT` (mm, m, inch), with the length scale applied to the body.
- **Checks and repair** (from SolidCraft's `step_in/checks.rs`): shell orientation, open shells reported as surface bodies or warnings, and SolidCore's `check_solid` and `validate`.
- **Limits** (`step/limits.rs`): file bytes (the 512 MiB drawing cap already applies), entity count, faces, poles, degree, and depth.
- **Tests:** synthetic Part 21 files for a box, a cylinder and a spline-faced body; volume and centroid against analytic values; inches vs mm; a hostile corpus (truncated files, cycles in references, huge counts, NaN numbers, deep nesting) that must give errors, never panics.

### Phase 2: products, assemblies, names and colours
- Walk `PRODUCT`, `PRODUCT_DEFINITION`, `SHAPE_REPRESENTATION`, `NEXT_ASSEMBLY_USAGE_OCCURRENCE`, `CONTEXT_DEPENDENT_SHAPE_REPRESENTATION` and `ITEM_DEFINED_TRANSFORMATION`, ported from SolidCraft's product walk with its caps on occurrences, instances and the work limit.
- **Assemblies map to blocks:** each product with a shape becomes a block definition, each occurrence a block insert with its placement, so a 200-bolt assembly stores one bolt. An option, `assemblies: "blocks" | "explode"`, places every body directly in model space instead.
- **Colours:** `STYLED_ITEM` and `PRESENTATION_STYLE_ASSIGNMENT` colours become entity true colours. Per-face colours are kept as data for when A9 (face colours) lands, and reported until then.
- **Names:** product names become block names (made unique and valid for DWG) and are kept in the entity's extended data.
- **Tests:** an assembly with a shared sub-assembly; the block count and insert placements; colours; the exponential-sharing cap.

### Phase 3: the writer
- `write_step` from `Solid3d` bodies, using `solidcore_step::write::product::products` as it is: each block with solids becomes an `ExportProduct`, each block insert a child with its placement, model space the root product, and entity true colours `Colour`.
- **Inserts scaled non-uniformly or mirrored** aren't rigid placements (`ExportError::NotRigid`). Write that occurrence's bodies with the transform applied, as a product of its own, and say so in a note.
- **Schemas:** AP214 as the default, which most programs read; AP242 as an option.
- **Blocks map back to an assembly structure;** entity colours to `STYLED_ITEM`; `INSUNITS` to the file's units.
- **Round-trip tests:** DraftCraft → STEP → DraftCraft keeps volume, centroid and bounding box to 1e-9 relative, keeps the block and assembly structure, and keeps the colours.

### Phase 4: commands, CLI, ribbon and languages
- Add `"step"` (and `"stp"`) to `import` and `export` in `crates/engine/src/cmd/exchange.rs`, with JSON params (`schema`, `assemblies`, `selection`, `units`) and read notes printed at the command line, as DWG and DXF reads do.
- `draftcraft-cli convert x.step y.dwg` and `y.dxf`, `draftcraft-cli info x.step`, and the same through MCP.
- Ribbon: STEP in Insert ▸ Import and Output ▸ Export (where AutoCAD puts import and export), with icons drawn in `icons.rs`.
- Every new interface string translated into the required languages (`ar`, `zh`, `fr`, `ru`, `es_419`, `it`, `zh_tw`, `he`), with menu entries in `zh.tsv`.
- **CHANGELOG:** STEP is behind `solids`, so no line until `solids` ships in release builds (decision I2). Then: "Open and save STEP files (3D solids, assemblies and colours)."

### Phase 5: STEP to DWG, and AutoCAD checks
- STEP parts often have **NURBS faces**. Saving them to DWG goes through the ACIS writer, which today produces spline faces AutoCAD 2027 refuses (error 75004; handoff A1). **STEP → DWG is only trustworthy for spline-faced parts once A1 is fixed** (Task 2 in `3D-dev-state.MD`). Until then, show a read note when an imported body has spline faces and is saved to DWG.
- **Owner checks in AutoCAD 2027:**
  - open DraftCraft's DWG of imported STEP parts (AUDIT, the SOLIDEDIT body check, MASSPROP against DraftCraft's MASSPROP);
  - open DraftCraft's exported STEP files with AutoCAD's own IMPORT, observed from the outside.

### Phase 6 (later)
- **AP242 tessellated** (triangle) models: read as a mesh body once DraftCraft has a mesh entity (handoff A11), with a read note until then.
- **STL export** from the display mesh, binary and ASCII: small, and useful for 3D printing.
- **IGES**, with SolidCraft's `iges_in` and `iges_out` as reference.
- **The browser build**, after the kernel runs in a Web Worker (handoff I1).
- **IFC groundwork:** the Part 21 reader and writer and the body conversion become shared code for a future IFC crate.

## 6. Dependencies and risks

| Risk | Effect | What to do |
|---|---|---|
| **A1: the NURBS writer** (AutoCAD refuses spline faces DraftCraft writes) | STEP → DWG of curved parts won't open in AutoCAD | Fix A1 before declaring STEP → DWG done; warn until then |
| SolidCore weak spots (blends, surface–surface intersection, NURBS trims; API at 0.0.x) | Some imported files won't make valid solids | Fall back to a surface body or a warning; never crash; report the kernel's issues upstream |
| Two SolidCore versions (SolidCraft's copy vs DraftCraft's pin `ce5c6e9`) | A ported fix may need newer kernel code | Move DraftCraft's pin forward to an upstream `tangency-labs/solidcore` commit, never to SolidCraft's copy |
| Huge assemblies | Memory and time | Blocks for shared parts, caps, parallel conversion as in SolidCraft's `parallel.rs`, and measured limits |
| Interpretation differences between programs (units, orientation, colour styling) | Wrong scale or colours | Test files from several sources; owner checks in AutoCAD |
| wasm | `solids` isn't in `draftcraft-web` yet | Keep `draftcraft-solid`'s wasm check green; browser STEP waits for I1 |

## 7. Test data

- **Synthetic files** written in tests: the preferred kind, small and readable.
- **Public test models:** the U.S. National Institute of Standards and Technology (NIST) publishes CAD test models, including STEP, that are U.S. Government works. Confirm the status of each file from its source page before committing it.
- **Files from programs we're allowed to run:** SolidCraft (MIT/Apache) and models the owner makes.
- **Every committed file needs its row in `ATTRIBUTION.md`** (`cargo xtask assets` enforces this).
- **Never use** sample files from a proprietary program's installer, or files whose licence can't be shown from the original source.
- **Oracles:**
  - analytic volumes, centroids and bounding boxes;
  - SolidCore's `check` and `validate`;
  - SolidCraft's CLI run on the same file (allowed: MIT/Apache);
  - the owner's AutoCAD 2027 MASSPROP.

  No GPL or LGPL program is used, read or run as an oracle.

## 8. Rough effort

| Phase | Size |
|---|---|
| 0: sync `3D` with `main` | Done in its own pull request (five conflicts: ATTRIBUTION, CHANGELOG, Cargo.lock, the ribbon and workspace menus) |
| 1: reader core | Medium |
| 2: products, assemblies, colours | Medium to large (most of SolidCraft's `step_in` logic) |
| 3: writer | Medium |
| 4: commands, CLI, ribbon, languages | Small to medium |
| 5: DWG and AutoCAD checks | Depends on A1 |
| 6: tessellated, STL, IGES, web | Later |

## 9. Definition of done (phases 1 to 5)

- A STEP part and a STEP assembly from at least three different programs open as DraftCraft solids and blocks with the right units, placements, names and colours, and with volumes matching each source to 1e-6 relative.
- DraftCraft's STEP files open in SolidCraft and in AutoCAD 2027 (owner-checked), with matching volumes.
- STEP → DWG of analytic parts opens in AutoCAD 2027, AUDIT-clean. Spline-faced parts too, once A1 is fixed.
- A hostile STEP corpus never panics, hangs or runs out of memory, with tests in `draftcraft-solid` and `draftcraft-io`.
- `cargo xtask ci`, `cargo xtask ci --solids` and the `draftcraft-solid` wasm check are green; `docs/solids.md` and `handoff.md` are updated.
