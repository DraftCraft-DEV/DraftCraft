# DWG in DraftCraft and CADCraft: what DraftCraft's own DWG code can learn

Analysis, 2 December 2026. DraftCraft 2.2.4 (`7e06c96`) against CADCraft 0.21.0 (`0f7940a`), craft-libs
`3f15fe5`. Measured on a 4-core, 15 GB Linux container with release builds.

**Scope.** The owner has decided that DraftCraft keeps its own DWG reader and writer. It does not adopt
CADCraft's approach (acadrust in a worker process, with DXF text in between) and does not depend on
craft-dwg or acadrust. So this report asks only what DraftCraft's own code can learn.

**Clean room.** I read CADCraft's own code (crates/io) and craft-libs' `craft-dwg` (`lib.rs`, `worker.rs`,
`proxy_transport.rs`, README), all MIT OR Apache-2.0. I did not open acadrust's source (MPL-2.0). It is
described here only from craft-dwg's documentation and from running `cadcraft-cli` on files. The DWG facts
come from the ODA public specification and from files.

## Summary

| # | Recommendation | Size | Effect (measured unless marked) |
|---|---|---|---|
| 1 | Make the DWG preview cheap and bounded | small, safe | 1M-entity save **41.3 s → 17.5 s**; MINSERT preview **22.5 s → 0.5 s, 1 GB → 117 MB**; the 100 MB TEXT no longer aborts (needs the text cap) |
| 2 | Replace the full read-back with a structural check (keep the full one for small drawings) | small–medium | check **7–8 s → 0.55 s** at 1M objects, no second drawing in memory; checks more than today |
| 3 | RECOVER salvages damaged DWGs: tolerant per-page decompression, then page-map and object-map rebuild | medium–large | all 14 files CADCraft opens and DraftCraft refuses are this case; truncated files (refused by both) are the next step |
| 4 | MESH decoder and encoder (already planned) | medium | MESH survives DWG → DWG and DXF → DWG |
| 5 | Carry undecoded class objects through DWG → DWG | large | other applications' objects, ACSH_*, ACDBASSOC* stop being lost on save |
| 6 | Report what the writer actually left out, not the estimate | small | no silent drop if the encoder ever refuses a record the estimate didn't predict |
| 7 | ARC_DIMENSION: no data loss; confirm group 70 against an AutoCAD file | tiny | closes a benchmark false positive |
| 8 | Tests suggested by CADCraft's workaround list | small each | finds problems before users do |

I don't recommend a worker process for anything in DraftCraft (section (d)).

## (a) The preview: where the save time and the 100 MB-text abort come from

`write_dwg_own` (`crates/io/src/lib.rs:177`) calls `dwg::write::preview(d)`
(`crates/io/src/dwg/write/preview.rs`) for every DWG save. The preview builds model space's display list
with `draftcraft_render::Options::default()` and rasterises it into a picture 256 px wide.

I timed each step with a temporary harness (kept in the scratchpad, not in the repository) that calls the
public `dwg::write::preview`, `write_dwg_own` and `read_dwg_with`:

| Input | DXF save | Preview | Whole DWG save | Peak RSS |
|---|---|---|---|---|
| one TEXT, 1 MB | 0.06 s | 3.4 s | 3.6 s | 339 MB |
| one TEXT, 5 MB | 0.2 s | 15.2 s | 15.9 s | 1.6 GB |
| one TEXT, 10 MB | — | 30.8 s | — | 3.2 GB |
| one TEXT, 100 MB, 8 GiB cap | — | **abort: "memory allocation of 32 bytes failed"** at 6.87 GB, inside `preview()` | — | — |
| MINSERT 100000 × 100000 of a circle | 0.001 s | 23.0 s | 22.9 s | 1.0 GB |
| 1M entities (lines, arcs, circles, texts) | — | 30.0 s | 45.3 s | 5.1 GB |

So the preview accounts for nearly all of the slow and failing saves in the benchmark. Three causes:

1. **The rasteriser strokes every primitive on its own.** The preview draws without anti-aliasing.
   `raster::is_hairline` (`crates/render/src/raster.rs:184`) counts a 1-px line as a hairline only when
   anti-aliasing is on, so each polyline is built as a path and stroked with round caps and joins, one at a
   time. At 1M entities the display-list build takes 2.4 s and the rasterising takes **24.2 s**. A PNG
   export of the same drawing at 2400×1600 is faster, because it draws anti-aliased and batches its
   hairlines.
2. **Detail is set for a plot, not for 256 px.** With the default `tolerance: 0.001` (world units) and
   `min_dash: 0`, curves are tessellated at full detail and every dash is generated. The MINSERT builds
   0.9M primitives, up to `MAX_BLOCK_EXPANSION`, for a picture of a few thousand pixels.
3. **Text shaping has no bound.** `draw.rs` calls `place_text_entity` on the whole string (≈320 bytes per
   character). `MAX_DISPLAY_POINTS` is charged only after shaping, so a 100M-character TEXT allocates about
   32 GB before any budget applies. PNG export has the same problem (5 MB text: 1.6 GB), and so,
   presumably, does the screen. It is worse for DWG because **a DWG field keeps only 65,535 characters**
   (`dwg_text_fits`, `crates/engine/src/cmd/file.rs`): the preview draws a text the file will never hold.

A prototype, measured and then reverted, changed two settings in `preview.rs`: `RasterOptions { hairline:
0.0 }` and `Options { tolerance: px/2, min_dash: 2·px }`, where px = the model extents ÷ 256.

| Input | Preview before | Preview after |
|---|---|---|
| 1M entities | 26.7 s, 3.2 GB | **2.5 s**, 2.6 GB (2.6 GB is the drawing itself) |
| MINSERT 10¹⁰ copies | 22.5 s, 1.0 GB | **0.5 s, 117 MB** |
| TEXT 1 MB | 3.8 s | 0.7 s |
| TEXT 5 MB | 15.6 s, 1.6 GB | 3.6 s, 1.6 GB (the text cap is still needed) |
| Whole 1M-entity DWG save | 41.3 s | **17.5 s** |

The pictures are equivalent: on `mi201-r2018.dwg`, 191 of 46,592 pixels differ, because the hairlines are
a little thinner.

**Recommendation 1 (small, safe PR):**
- `crates/io/src/dwg/write/preview.rs`:
  - draw hairlines (`hairline: 0.0`);
  - build at one preview pixel of detail (`tolerance`, `min_dash` from `d.extents(&Space::Model)`);
  - set a small point budget of its own, a few million points rather than 64M.
- `crates/render/src/draw.rs` (TEXT, ATTDEF, ATTRIB, MTEXT arms) and/or `draftcraft_fonts::place`: shape
  at most a bounded number of characters per text. Use 65,536 for display; the rest can be drawn as its
  estimated baseline box. When `min_dash > 0`, skip shaping a text whose height is under about one pixel.
  This also fixes PNG and PDF export, and the screen.
- Tests: a hostile-input test that saves a DXF with one multi-megabyte TEXT as DWG and asserts the preview
  stays within a primitive count (in `crates/io/src/dwg/write/tests.rs`, and in the spirit of
  `hostile_dxf_does_not_panic`). The existing preview tests check the picture.
- `CHANGELOG.md` ▸ Improved: "Saving large drawings as DWG is much faster."

## (b) The read-back check (`check_dwg`)

`check_dwg` (`crates/io/src/lib.rs:239`) reads the whole file back into a second `Drawing`, then checks
only that it isn't empty. At 1M entities:

- **Full read-back:** 7–8 s, about 18% of the original save time, and once the preview is fixed the
  largest single step. It also holds a second drawing in memory. The peak during the save is 5.1 GB,
  against 2.6 GB for reading the file.
- **Structural check:** 0.55 s, ~14× cheaper. I prototyped it as `DwgFile::open`, then `objects()`, then
  `read_object` on every entry. It found all 1,000,089 objects and 1,000,006 entities, none of them
  unreadable.

The structural check proves more than today's test if it compares **counts by type** with what the writer
encoded (`Objects::objects` in `dwg/write/mod.rs` already lists each encoded record's kind and handle). The
current check accepts any non-empty read-back.

The never-lose-work guarantee is not at risk. `crates/engine/src/atomic_write.rs` already writes to a
temporary file and renames it, and the check runs before any byte reaches the disk.

**Recommendation 2:**
- `crates/io/src/lib.rs`:
  - `write_dwg_own`: `drop(tags)` and the preview before checking (a free memory win; the record list is
    alive during the read-back today).
  - `check_dwg`:
    1. container and object map reopen;
    2. every object opens;
    3. per-type counts equal the encoded ones;
    4. the header reads.
  - Keep the full read-back when the drawing is small (say ≤ 250k objects, where it costs ≤ 2 s) and in
    tests and `draftcraft-cli roundtrip`. An environment switch can force it.
- `crates/io/src/dwg/write/mod.rs`: return the encoded counts with the bytes.
- Optional: decode every object's fields without building a `Drawing`, a middle tier if the owner wants
  field-level assurance on large files.
- A background-thread read-back (write the temporary file, verify, then rename) is possible with
  `atomic_write`, but it adds UI states. The structural check makes it unnecessary.

**Expected 1M-entity save** with recommendations 1 and 2: about 17.5 − 7 ≈ **10–11 s** (an estimate).
That is against 44 s today and ~21 s for CADCraft on the same machine; by extrapolation, ~35 s at 3M
entities against CADCraft's 47.7 s. On this machine, open + save of the 1M file took DraftCraft 51.2 s /
5.1 GB and CADCraft 31.2 s / 2.7 GB; opening alone, 7.2 s and 10.4 s.

## (c) MESH and ARC_DIMENSION

**MESH (`AcDbSubDMesh`).** DraftCraft has no model for it, so the DXF reader keeps it as raw groups
(`EntityKind::Unknown`) and the DXF writer puts it back. The DWG writer has no encoder: the entity falls
through `annotation::entity` and is counted in `Unwritten`. The DWG reader has no decoder either
(`more_shapes` in `crates/io/src/dwg/entities.rs`): AutoCAD's `mesh-2018.dwg` opens with the note "2 of
137 object records couldn't be read … (MESH × 2)". The loss is reported, not silent: `not_saved_as`
counts Unknown entities on a DWG save. It is already known and planned in `DWG-support-3d.md` on the
`3D` branch, item 3, with the owner's decision that this codec work goes to `main`.

**Recommendation 4: a medium PR to `main`.**
- Decoder: `crates/io/src/dwg/entities.rs` (`more_shapes` → `Body::Unknown("MESH", groups)`, as
  OLE2FRAME does).
- Encoder: `crates/io/src/dwg/write/annotation.rs`, plus a `MESH` / `AcDbSubDMesh` class row in
  `write/mod.rs`.
- Add `"MESH"` to `DWG_WRITES` in `crates/engine/src/cmd/file.rs`, so the save no longer reports it lost.
- The field order comes from the ODA specification where it covers the type. Check it against the AutoCAD
  pair already in the repository: `acad-solids/mesh-2018.dwg` against `mesh-2018.dxf` (vertices, faces,
  edges, creases, groups 71/72/91–95/140).
- Tests: decode `mesh-2018.dwg` and compare with the DXF; round-trip DXF → DWG → DXF in every version.

**ARC_DIMENSION: no loss in DraftCraft.** I verified it with a DXF of ARC_DIMENSION with group 70 = 40
(8 | 32, as ezdxf writes it), saved as DXF and as DWG and back. The entity stays `ARC_DIMENSION` with its
`AcDbArcDimension` subclass, and reads back as `DimKind::ArcLength`. Only group 70 changes to 37
(5 | 32). That is deliberate: `crates/io/src/dxf_write/entity.rs` says "The values AutoCAD gives its
arc-length … dimensions". DWG stores no dimension type for it (the class says what it is), so the DWG
side is unaffected. ezdxf reads `dimtype & 15 == 5` as angular, which is why the benchmark flagged it.

**Recommendation 7:**
- Draw an arc-length dimension in AutoCAD, save it as DXF (black-box observation, allowed), and add the
  file to the test data with its `ATTRIBUTION.md` row.
- If AutoCAD writes 37, close the finding and have the benchmark compare entity type and subclass instead
  of dimtype. If it writes 40, change the constant.

## (d) Worker-process isolation: not worth adopting

craft-dwg needs a worker because acadrust is third-party code used unmodified. It allocates from sizes
the file declares and cannot be made to stop, so an allocation failure can only be contained by killing a
child process. DraftCraft owns its decoder: counts are bounded before allocation, objects fail one by one
into `Unread`, and `catch_unwind` guards the commands.

None of the 84 damaged files below made either program crash or hang. The one abort found (the 100 MB
text) is an unbounded allocation in DraftCraft's own render code, and the fix there is a budget, not a
process.

A worker would also:
- not exist on wasm, so the browser build would need a second path;
- need the whole `Drawing` serialised to the child for a preview;
- add a 30-minute timeout and a binary protocol to maintain.

Keep the rule instead: every allocation that grows with input is bounded (recommendation 1 closes the
text gap).

## (e) Damaged DWGs: what acadrust (black box) opens that DraftCraft refuses

I made 84 damaged copies of the six AutoCAD-saved `mi201` DWGs (2000 to 2018) with a fixed seed:

- 5 truncations;
- 1 re-tagged version;
- 5 regions of 4 KB filled with zeros;
- 3 sets of 10 random bit flips.

I ran both CLIs' `info` on them:

| Damage | DraftCraft opened / refused | CADCraft opened / refused |
|---|---|---|
| cut (25–99%) | 2 / 28 | 2 / 28 |
| re-tagged version | 0 / 6 | 0 / 6 |
| zero-filled 4 KB | 13 / 17 | 22 / 8 |
| 10 bit flips | 12 / 6 | 17 / 1 |
| **all** | **27 / 57** | **41 / 43** |
| entities recovered (of 34 × 84) | 879 | 1,072 |

**Every one of the 14 files that CADCraft opens and DraftCraft refuses has the same cause: one damaged
LZ77-compressed page of `AcDb:AcDbObjects` in the R2004 layout** (2004, 2010, 2013, 2018). DraftCraft
refuses the whole file with "unexpected opcode", "literal run … overflows page size" or "copy of N bytes
overflows". CADCraft goes on: seven of the 14 come back with 31–34 of 34 entities, and seven with 0
entities (an empty drawing with a long note). Each R2004 data page is compressed on its own (ODA
specification, R2004 data section pages), so one bad page needs to cost only the objects stored in it.

Neither program opens a truncated R2004+ file. The page map and section map sit at the end of the file,
so "page map: system page header … past end of file" was the most common refusal (18).

RECOVER (`crates/engine/src/cmd/audit.rs`) calls the same reader as OPEN, so today it cannot salvage
more than OPEN does.

**Recommendation 3, in order:**
1. **Tolerant decompression.** In `crates/dwg/src/lz77.rs` and the R2004 section assembly
   (`crates/dwg/src/read/r2004.rs`): when a page fails to decompress, keep the bytes decoded so far,
   zero-fill to the page's declared size, record "AcDbObjects page N damaged", and continue. Objects whose
   bytes fall in the hole fail individually and are counted in `Unread`, as now. This alone covers the 14
   files.
2. **OPEN and RECOVER separated, as AutoCAD does.** OPEN may stay strict and say "the file is damaged; use
   RECOVER". RECOVER passes a tolerant mode down (a `ReadOptions` beside `DwgReader` in
   `crates/io/src/lib.rs`, and into `DwgFile::open`). A salvage that yields 0 of the file's entities says
   so plainly.
3. **Beyond CADCraft, for truncated files** (28 of 30 refused by both):
   - Rebuild the R2004+ section map by scanning for data-page headers. Each starts with a 32-byte header
     masked with `0x4164536B ^ offset` (ODA specification, R2004 data pages) and names its section,
     sizes and checksum.
   - For R2000, when `AcDb:Handles` is missing, rebuild the object map by walking the object records
     back to back (each starts with its MS size and handle).
   - Re-tagged files (6 of 6 refused by both): if the declared version's container fails, try the other
     layouts by structure.
4. Each salvage path lands with its damaged file in the tests, and gets a fuzz case in the spirit of
   `crates/engine/tests/panic_hunt.rs`.

## (f) Other things in CADCraft's DWG handling

- **Notes.** Both programs note what was skipped by type. DraftCraft's are better: they name the decoded
  type ("XRECORD (not decoded)"), where CADCraft's often say "unknown" or "type 141". Nothing to learn.
- **Limits.** Both refuse DWGs over 512 MB. CADCraft also caps its 1 GB DXF rendition, which DraftCraft
  doesn't need. Missing in DraftCraft are the **render-side** budgets for the save path (recommendation 1).
- **Unwritten counts reaching the user.** The engine saves through `hooks.write`
  (`crates/engine/src/cmd/file.rs:195`), and `write_with` discards the writer's `Unwritten`
  (`.map(|(dwg, _)| dwg)`). What the user is told comes from the estimate `not_saved_as` (Unknown entity
  types), which doesn't see objects and doesn't follow encoder changes. **Recommendation 6 (small):** use
  `write_noted` for drawing saves and report the union of the estimate and the actual counts.
- **Kept foreign objects (recommendation 5).** CADCraft turns another application's objects and entities
  that its decoder keeps only as raw records into ACAD_PROXY_OBJECT and ACAD_PROXY_ENTITY (common data,
  data bits, strings, handle streams), so a DWG → DWG save keeps them (`proxy_transport.rs`,
  `application_objects`). DraftCraft counts them as `Unread`, and saving loses them. With its own codec,
  DraftCraft could do better than proxies:
  - keep the undecoded record's bit streams with the file's handles (it already keeps other programs'
    handles: `bump_handseed`);
  - write them back unchanged when saving to the same version family, and as proxies otherwise;
  - count what can't be carried.

  This would also cover the ACSH_* and ACDBASSOC* records listed in `DWG-support-3d.md` until each gets
  its own codec. Files: `crates/io/src/dwg/carry.rs`, `draftcraft_doc::foreign`,
  `crates/io/src/dwg/write/objects.rs`.
- **Version of kept groups.** CADCraft found that objects carried over from a 2018 file and written as an
  older DWG can carry a class version too new for it (mental ray render settings), and the ODA File
  Converter then rejects the whole file. DraftCraft should test this: open an AC1032 drawing with render
  settings, save it as 2000 and 2004, and check the result in the ODA File Converter (black box).
- **Orphaned DGN line-style components.** CADCraft met an 83 MB MicroStation-derived drawing in which
  888,483 of 889,053 `LS*COMPONENT` objects were orphaned: AutoCAD's PURGE removes them. DraftCraft keeps
  such objects raw (`dxf_raw`, `dwg/carry.rs`). Test the memory and time on such a file, and consider
  leaving out orphaned components with a note, as PURGE would.
- **Drawing variables dictionary.** CADCraft found that Vectric Aspire reads a 2004 DWG without
  `AcDbVariableDictionary` as empty. DraftCraft writes one (`dwg/write/variables.rs`); add a test that a
  2004 save has it.
- **Current layer, dimension style and text style by name** (CADCraft #1051, #1650, #2252). DraftCraft
  resolves header handles to names on read (`dwg/mod.rs`) and names to handles on write (`Cx::layer`).
  Nothing to do.

## Method notes

- The harness, damage generator and classifiers are in the session scratchpad (`scripts/`). The
  preview prototype was reverted; the working tree is unchanged apart from this file.
- Building `cadcraft-cli` compiles acadrust as a dependency. I only ran it; I didn't read its source.
