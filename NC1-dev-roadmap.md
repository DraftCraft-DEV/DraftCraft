# NC1 development roadmap: handoff to the local session

This is a handoff note for whoever finishes NC1 work locally. The design is in `docs/nc1-plan.md`, with
the owner's decisions. The code as it is now is described in `docs/dstv.md`. The rules are in
`AGENTS.md`: never crash, every change goes through a draft PR, a CHANGELOG line, and eight translations
for every new interface string.

## Where things stand (2026-12-11)

| What | State |
|---|---|
| `NC1` branch | Created from the DWG head; the plan merged as #181, the decisions as #183. |
| Save As fix on `main` | #182 merged. Save As offers STEP and ACIS only for 3D solids. Other types are refused with a reason in a "Not saved" dialog. |
| Step 1: keep the part, save it back | **PR #184** (`claude/nc1-keep-part` → `NC1`), draft. It also merges `main` into `NC1`. |
| Steps 2–6 | Not started. |

### PR #184: what's left

- CI's `gate-solids` failed on `the_part_travels_with_the_drawing_in_dwg_and_dxf`. With 3D solids, a
  part reopened from **DXF** counted as edited, because the solid's body and mesh are stored again on a
  round trip. That made Save As `.nc1` refuse it.
- Fix: commit `a8496d9`, local, **possibly not pushed yet**. `same_geometry` in `crates/io/src/nc1.rs`
  compares two solids by:
  - placement;
  - face count and edge count;
  - volume;
  - the bounding corners of the mesh, in drawing coordinates.

  Other entities are compared number by number. Each number must agree to within a millionth of its size.
- To do:
  1. `git log origin/claude/nc1-keep-part..` to see whether the fix is pushed; push it if not.
  2. Run `cargo nextest run --workspace --lib --features draftcraft/solids,draftcraft-cli/solids nc1`
     (the same command CI's `gate-solids` runs).
  3. Watch CI until both gates are green.
- Check: an edit smaller than a millionth of the part's size goes unnoticed and the old file is written.
  That is acceptable for a steel part in mm. Step 4 replaces this check with a rebuild anyway.

### How step 1 works

- **Opening.** `crates/io/src/nc1.rs` `read` stores the file's text as XDATA on the part's first
  entity. The application name is `DRAFTCRAFT_NC1`; the groups are:
  - 1000 `NC1 1` (the form);
  - 1070 whether lines end in CR LF;
  - 1070 whether the text ends with a line end;
  - one 1000 per line.

  It isn't in `OWN_APPS`, so the DWG and DXF writers keep it like other applications' XDATA.
- **Not kept** when the file is over 15 000 bytes (AutoCAD keeps 16 KB of XDATA per object), a line is
  over 250 characters, or the text isn't UTF-8 without control characters. A note on opening says so.
- **Saving.**
  - `write_framed` sends `*.nc1` to `nc1::write`. It rebuilds the part from the kept text and compares
    it with model space: same → the kept bytes; different → refused as edited; no kept part → refused,
    pointing to NC1OUT.
  - The engine (`crates/engine/src/cmd/file.rs`): `has_nc1_part`; `save_as_types` adds "Steel part
    (NC1)"; `save_as_refusal` refuses `.nc` and refuses `.nc1` when there's no part.

## The owner's decisions

1. Part data is stored in **XDATA** on the part's entities.
2. **Layer map:** default layers `NC1-OUTLINE`, `NC1-HOLES`, `NC1-MARK`, `NC1-SCRIBE`, editable in the CAM
   options. An opened NC1 file puts its features on them.
3. **Plates first** (steps 1–4); profiles (step 5) come later.
4. **Edited part:** Save As `.nc1` keeps the header and part data and **rebuilds the outline and holes
   from the edited geometry**.

## Next steps: one draft PR each into `NC1`, each on top of the previous open one

### Step 2: part data in the interface

- **Part data.** The header fields (order, drawing, phase, piece, grade, quantity, profile, code,
  thickness) become structured XDATA under `DRAFTCRAFT_NC1`, next to the kept text. Use a new form
  `NC1 2` and keep reading `NC1 1`. Parse the header with `draftcraft_dstv::read_nc1_bytes`.
- **Properties palette.** A "Steel part" section for an entity that carries part data, with the fields
  editable.
  - It edits through a command (`crates/engine/src/cmd/*`, for example `nc1part {field, value}`), never
    directly from the UI.
  - The JSON form never opens a dialog.
- **NC1OUT.** `crates/engine/src/cmd/nc1out.rs` takes the fields from part data when it's there, instead
  of asking for them.
- **Saving.** Save As `.nc1` of an unedited part with **changed header fields** writes the kept text
  with the header rewritten. `draftcraft_dstv::write_nc1` round-trips, so read the part, set the
  fields, and write it.
- **Tests.**
  - Edit a field, Save As, reopen: the field changed and the rest of the file is the same.
  - Hostile XDATA (a damaged form, huge or non-numeric numbers) neither crashes nor is accepted.
  - A UI test for the Properties section.
- New labels go into `ar zh fr ru es_419 it zh_tw he` (`crates/ui-egui/src/i18n/*.tsv`), and a
  CHANGELOG line under `### Improved`.

### Step 3: CAM data and the layer map

- **Per-object feature kinds**, stored as XDATA on the feature entity:
  - circle: drilled, punched or punch mark;
  - closed polyline: outline or cut-out;
  - text: marking (`SI`);
  - line: scribing (`KO`).
- **The drawing's layer map** is stored as a DraftCraft dictionary entry or a header variable, like the
  existing `DRAFTCRAFT_*` dictionaries (see `dxf_raw.rs` `MODELLED_KEYS`). Defaults come from the owner's
  decision. It's set in a "CAM options" dialog opened by a command, with a ribbon place and an icon drawn
  in `icons.rs`.
- **Flat drawings.** An opened part's flat drawing puts each feature on its mapped layer, creating the
  layers.
- **NC1OUT and Save As** write holes, markings and scribing from the feature kinds and the layer map. Add
  `SI`/`KO`/`PU` writing in `crates/dstv/src/nc1.rs` if the writer doesn't have it, with read-back
  tests.
- **Tests:** a part drawn by hand on the mapped layers writes the same file as the opened part.

### Step 4: a plate from a 3D solid, and edited parts

- **What counts as a plate:** two parallel planar faces at a constant thickness, every other face
  perpendicular to them.
  - Find the outline, cut-outs and round holes on the large face with **exact geometry** from the
    kernel (`draftcraft-solid`), never from the mesh.
  - Otherwise refuse with a reason.
- **Edited parts.** Save As `.nc1` rebuilds the outline and holes from the edited geometry, keeping the
  header, part data and the blocks the drawing doesn't draw: bevels, markings, scribing. For a flat
  drawing, use the geometry on the mapped layers. This replaces step 1's "edited → refused".
- **Tests:**
  - box minus cylinders → the expected `AK` and `BO` blocks;
  - a non-plate solid → refused;
  - an opened plate with a hole moved → the new position in the file, the header unchanged.
- Run with `cargo xtask ci --solids`.

### Step 5: profiles

- A solid that carries profile part data (I, U, L, M, T) is written face by face (`v`, `o`, `u`, `h`),
  with each face's holes and contours found on that face.
- Use the profiles the reader already builds (`crates/dstv/src/member.rs`); round sections come later.
- **Tests:** read a profile, write it, read it again: the same member, within a tolerance.

### Step 6: many parts at once

- One file per part, named from its piece mark, for every part in the drawing or the selection. Then a
  summary of what was written and what was skipped, and why.
- **Tests:** the name of a duplicate piece mark gets a suffix. A hostile piece mark (path separators,
  `..`, empty) is cleaned before it is used as a file name.

## Watch out for

- **Customer data:** the DWG corpus (`DWG.zip`) is customer data. Never commit it or anything made from
  it, and don't quote its file names in PRs. It has no NC1 files. NC1 tests use parts made up in the
  shape the DSTV standard describes (`crates/io/src/nc1_tests.rs`, `crates/dstv/src/nc1_tests.rs`).
- **Plugins:** `crates/dstv` is shared with the SolidCraft plugins `nc1-import-plugin` and
  `nc1-export-plugin`. They pick up changes by repinning to a DraftCraft commit, and need a PR in their
  repository; never push to their `main`.
- **CI billing:** CI on SteelCraft is blocked by GitHub billing (Settings ▸ Billing & plans). SteelCraft
  PR #27 repins to DraftCraft `main` `ed948b4`.
- **Repinned plugins:** the drawing-import and drawing-export plugins were repinned to `main` `ed948b4`
  (commits `418fa5f` and `f24e271`). Those were pushed straight to their `main` without a PR; review
  them, or revert and resubmit as PRs.
- **Before every commit:** `cargo xtask ci` (add `--solids` from step 4). The GPU stencil test fails
  without a graphics adapter; that is expected on a machine without a GPU.
- **Later, separate from NC1:** writing 2D curves to STEP and SAT as wireframe, so a 2D drawing can be
  saved as STEP.
