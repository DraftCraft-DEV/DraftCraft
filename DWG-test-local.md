# DWG branch: handoff for local testing

This is the handoff to the owner's local session, which runs the extensive tests and merges `DWG` into `main`.
The cloud sessions that built this branch never merge `DWG` into `main`.
Also read `docs/dwg-fidelity.md`, the fidelity map. It holds every measurement in full.

## What the branch is for

DraftCraft should read, understand, write and save real DWG and DXF drawings with as little loss as possible.
The measure is a corpus of 1,604 real files (833 `.dwg`, 771 `.dxf`) from a steel fabricator's daily work, sent by customers who use many different programs.

**The corpus is customer data.** It is not in the repository and must never be committed, uploaded or quoted: not its files, not anything derived from them, not even its file names.
Every regression test on this branch uses a drawing the test writes itself, or the attributed test data under `crates/io/tests/data`.
Out of scope: WebAssembly size and limits. They get their own session; the branch only keeps `cargo xtask wasm` passing.

## How the work was done

- **One draft pull request per goal, into `DWG`.** The owner merged them in ascending order. From #171 on, each branch started on the head of the previous open pull request, so each one merged without conflicts.
- **One session led, two followed one step behind.**
  - This session decided what DWG behaviour is right and took each step first.
  - The SteelCraft session (import through the `draftcraft-dwg` codec) and the plugins session (`drawing-import-plugin`, `drawing-export-plugin`) each ran the same step against their own repositories one step later.
  - So a regression in DraftCraft showed up in a consumer before the next step.
- **Each step went:**
  1. Survey the corpus.
  2. Group what is lost or changed.
  3. Find the cause from the files themselves, using public specifications (Autodesk's DXF Reference, the ODA's DWG specification) and AutoCAD's own DXF of the same drawing where the corpus has one.
  4. Fix it with a regression test that fails without the fix.
  5. Measure again.
- Clean-room throughout: no Autodesk program internals were examined, and no GPL source was read.

## Pull requests

| # | What it does |
|---|---|
| 160 | (in `main`) DWG draw order, leftovers of deleted owners, CR-ended DXF; the fidelity map |
| 161 | Round trip: keeps what files hold when saved again (dimension text and measurement, tilted entities, layer-0 attributes, ~80 header settings, name case, table text height, annotative scales) |
| 162 | MATERIAL with every property, the layer's material, `$CMATERIAL` |
| 163 | SUN, RAPIDRTRENDERSETTINGS, PLOTSETTINGS |
| 164 | FIELD and FIELDLIST |
| 165 | Unused IMAGEDEFs kept; annotative data no longer reported as left out |
| 166 | A reader for R11/R12 DWG; 3D solids with no isolines; the status report |
| 167 | Each image's IMAGEDEF_REACTOR written in DWG |
| 168 | A layout's extension dictionary kept (DWG and DXF) |
| 169 | Plot style names nothing uses kept |
| 170 | Unedited justified text and attributes keep their stored baseline start |
| 171 | References to annotation scales kept: a scale is known by its name, not its dictionary key (272 files, 1,500 records were nulled) |
| 172 | Fidelity map: the corpus's solids hold spline surfaces (documentation) |
| 173 | 2010 visual styles with the older colour group go through DWG (45 files, 864 styles) |
| 174 | The DXF writer keeps about 45 more header variables (dimension, UCS, limits and others) |
| 175 | The header's dimension overrides kept: new dimensions drawn after a save keep the drawing's sizes; editing a dimension style clears the overrides, as before |
| this | Final measurement, fidelity map, this file |

## Measured on the corpus

Measured with `DWG` at 276ecfe (#175 merged), against the step-1 baseline at c85596b (#170).

Reading (survey, `dwg_corpus`), unchanged by the last steps, which are about saving:

| | Start of the work | Final |
|---|---|---|
| Files that open (DWG and DXF) | 1,585 of 1,604 | **1,604 of 1,604** |
| DWGs read with nothing left out | 218 of 779 (R12 not read) | **511 of 789** |
| Objects left out, all DWGs | 128,649 | **84,724**; most are entity plot style references (40,447) and leftovers of deleted owners (25,607), then the waiting goals |
| Crashes | 0 | **0** |

Saving (round trip, `draftcraft-cli roundtrip`, 1,435 files, 4 routes each):

| | c85596b | 276ecfe |
|---|---|---|
| Open, save or reopen errors | 0 | **0** |
| Records lost, DXF → DXF | 7,929 | **1,646** |
| Records lost, DXF → DWG | 3,649 | **1,011** |
| Records lost, DWG → DXF | 276,123 | **248,930** |
| Records lost, DWG → DWG | 244,869 | 244,869 (mostly anonymous blocks nothing uses, dropped on purpose) |
| DXF → DWG routes with nothing lost or left unwritten | 634 of 764 | **663 of 764** |
| Objects not written, DXF → DWG | VISUALSTYLE 864, proxy 168, MENTALRAYRENDERSETTINGS 14 | proxy 168, MENTALRAYRENDERSETTINGS 14 |
| XRECORDs with a scale reference nulled (DWG → DWG) | ~1,500 in 272 files | PENDING |
| Header DIM* values replaced on save (DWG → DWG) | up to 90 files | 0 |
| Header variables lost DWG → DXF | ~45 variables in up to 661 files | 0 of those |

VISUALSTYLE "changed" counts went up in DXF → DWG: those styles were lost before and are written now, regrouped into AutoCAD's 2010 layout, so their group order differs from the source DXF.

## Testing locally

Run the full gate first. A change touching solids also runs `cargo xtask ci --solids`:

```bash
cargo xtask ci
```

- `gpu_viewport_stencil::clipped_viewport_contents_draw_only_inside_their_outline` needs a GPU adapter. It failed in the cloud containers, which have none, on `DWG` and `main` alike; it should pass on a machine with a GPU.
- Three tests fail only on macOS (see `AGENTS.md`).

The regression tests of the last steps, by file under `crates/io/tests/it/`:

- `annotative_roundtrip.rs` (`a_reference_to_an_annotation_scale_survives_dxf_and_dwg`)
- `style_objects_dwg.rs` (`a_2010_visual_style_with_the_older_colour_group_goes_through_dwg`)
- `kept_settings_roundtrip.rs` (`more_header_settings_survive_dxf_and_dwg`)
- `acad_interop.rs` (`the_headers_dimension_overrides_survive_dxf_and_dwg`)
- `layout_xdict_roundtrip.rs`, `plot_styles.rs`, `unused_images.rs`
- `dwg_roundtrip_losses.rs`, `materials_roundtrip.rs`, `render_settings_roundtrip.rs`, `fields_roundtrip.rs`

Run them with:

```bash
cargo test -p draftcraft-io --test it
```

### With the corpus

Keep the corpus outside the repository. The survey writes one JSON line per file and runs under `catch_unwind`, so a panic is reported, not fatal. Run four parts in parallel:

```bash
for i in 0 1 2 3; do cargo run --release -p draftcraft-io --example dwg_corpus -- /path/to/corpus $i/4 > survey$i.jsonl & done; wait
```

The round trip opens each file, saves it as DXF and DWG, reopens it, and writes `report.md` and `report.json`:

```bash
cargo run --release -p draftcraft-cli -- roundtrip /path/to/corpus --out /path/outside/repo/rt
```

With `DRAFTCRAFT_CORPUS_STRICT=1` it fails on any file that doesn't open, save or reopen.

What to expect:

- every file opens;
- no crashes;
- no save or reopen errors;
- the "lost on save" list limited to the open items below.

### By hand, in AutoCAD and in DraftCraft

The automated round trip compares DraftCraft with itself. These checks need a person and AutoCAD as a black box:

1. Open a few corpus DWGs of each version (R12, 2000, 2004, 2007, 2010, 2013, 2018), save them from DraftCraft as DWG and as DXF, and open the results in AutoCAD. Check that:
   - AUDIT finds nothing;
   - nothing asks for recovery;
   - layouts, viewports, title blocks, hatches, dimensions, tables, images and materials look as before.
2. In a drawing whose header has dimension overrides, draw a new dimension in AutoCAD after the DraftCraft save. It should have the drawing's sizes (#175).
3. In an annotative drawing, check that annotative objects still show at each scale after the save (#171).
4. Save a 2010 DXF from another program as DWG and open it in AutoCAD: the visual styles should be there (#173).

## Open items (not defects of this branch, or waiting for data)

- **Waiting for AutoCAD DXFs of the same drawings.** Each needs an AutoCAD DWG with AutoCAD's DXF of the same drawing at the same version, to tell what each field is; the corpus has none for these:
  - associative arrays and constraints (ACDBASSOC*, 123 files);
  - tables' content (51);
  - MText attribute context data (41);
  - proxy objects (39);
  - AutoCAD Architecture objects (31 files, 10,818 objects).
- **Objects lost in DWG → DWG.** Dictionaries, fields, XRECORDs and assoc data in 71 files. All sampled ones belong to the unread objects above (AEC objects, table cells, the associative network), so they go with those goals.
- **A clip entity named by a block's VIEWPORT that exists nowhere in the file** (32 files): a dangling reference. Dropping it is right.
- **DXF → DWG:**
  - proxy objects in 7 R14 DXFs (168 objects);
  - MENTALRAYRENDERSETTINGS (14 files): there is no AutoCAD twin to verify the DWG fields;
  - the data store (ACDSDATA, 14 files).
- **Smaller round-trip changes:**
  - FIELDLIST contents (36 files) and dictionary groups (171);
  - name case of `$CELTYPE` `BYBLOCK` and of some dimension and multileader style names;
  - `$DIMLTYPE`/`$DIMLTEX1`/`$DIMLTEX2`;
  - `$PEXTMIN`/`$PEXTMAX` (computed);
  - `$INTERFEREOBJVS`/`$INTERFEREVPVS`;
  - block extrusion.
- **R11/R12 DWG.** The reader is new. Remaining entities and tables are listed in the fidelity map.
- **Plane and other ACIS surfaces written from DXF to DWG:** work in progress on branch `claude/dwg-dxf-to-dwg-4`. The owner parked it; it is not in this branch.
- **Normalised on purpose:**
  - an ellipse, MTEXT or LEADER with extrusion −Z is written mirrored into +Z;
  - anonymous blocks nothing uses are dropped (#495).

## The consumers

CONSUMERS
