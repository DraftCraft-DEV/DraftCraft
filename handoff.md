# Handoff: finishing 3D in DraftCraft, everything still missing compared with AutoCAD

Rewritten 2026-11-15 for the agent that takes the work over; updated 2026-11-17 after the
`feat/solids-3d-finish` round (merged into `3D` on 2 Dec 2026; section 1 lists what it added, section 3 what is still open, and **A1 now
has AutoCAD's verdict on the NURBS writer with the diagnosis and the fix**). This file is the to-do list: everything that
DraftCraft's 3D still lacks compared with AutoCAD's 3D Modeling workspace, checked against the code at the
tip of `feat/solids-3d` (commit `afccf044` and this file). The goal set by the owner is that DraftCraft's 3D works
**like AutoCAD's and is perfectly compatible with AutoCAD**: what AutoCAD saves opens here as the same
objects, and what DraftCraft saves opens in AutoCAD as AutoCAD's own objects.

- **Branch:** `3D`. It holds the `feat/solids-3d` and `feat/solids-3d-finish` work and has `main` merged in (2 Dec 2026). Earlier notes naming `feat/solids-3d-finish` mean `3D` now. **Remote:** `origin` is now
  `DraftCraft-DEV/DraftCraft`. Commit and push to this branch and its pull request; never to `main`, and
  never merge the PR (the owner merges).
- **Feature:** everything 3D is behind the cargo feature `solids`. Without it, the build, the tests and the
  wasm build must stay exactly as they are.
- **Read first:** `AGENTS.md` (the rules; they outrank this file), then `docs/solids.md` (how the 3D code
  works; keep it current as you go), then this file.

---

## 1. What already works (don't redo it)

Verified in the code and, where it says so, in AutoCAD 2027.

**Kernel and document**
- `crates/solid` (`draftcraft-solid`, L0) is the only crate that names the kernel (solidcore, pinned to
  `tangency-labs/solidcore` `ce5c6e9`) and the ACIS record reader (`cadmpeg-asm` 0.6.12).
  `cargo xtask layers` enforces this.
- `EntityKind::Solid3d` (`crates/doc/src/entity/solid3d.rs`): the exact body (solidcore `.smb`), a
  placement matrix, a display look, face/edge counts, volume, and `body_entity` (saved back as BODY).
  MOVE, ROTATE, SCALE and MIRROR change only the placement.

**Commands** (`crates/engine/src/cmd/solids/*`, all `CommandSpec`s with JSON form, interactive prompts and tests)
- BOX, WEDGE, CYLINDER, CONE, SPHERE, TORUS (`prims.rs`).
- EXTRUDE (with taper), REVOLVE (`sweep.rs`; despite the file name there is no SWEEP command).
- UNION, SUBTRACT, INTERSECT (the region commands, using the kernel when solids are selected).
- SLICE, FILLETEDGE, CHAMFEREDGE, SOLIDEDIT (**Shell only**), INTERFERE (`edit.rs`).
- MASSPROP for solids and regions (exact for regions with arcs).
- FLATSHOT, SECTION (`views.rs`).
- VPOINT (+ `vpoint.top` … `vpoint.nwiso`), 3DORBIT, PLAN, VSCURRENT (+ `vscurrent.*`) (`look.rs`).
- Multi-object commands are all-or-nothing (`Session::all_or_nothing`).

**3D view** (`crates/engine/src/view3d.rs`, `crates/ui-egui/src/canvas/view3d.rs`, `view3d_overlay.rs`)
- Orthographic only, painted on the CPU with egui's painter, one view per drawing (model space only).
- Nine visual styles: 2D Wireframe, Wireframe, Hidden, Realistic, Conceptual, Shaded, Shaded with Edges,
  Shades of Gray, X-Ray.
- ViewCube (26 spots, drag to orbit, compass, Home, right-click menu), navigation bar (zoom extents/in/out,
  orbit), viewport controls `[-][view][style]`.
- Picking: a click picks the front-most solid; edge/face picks for FILLETEDGE, CHAMFEREDGE and Shell go
  along the line of sight; a point prompt gives the point on the XY plane.

**Interface**
- *3D Modeling* workspace and ribbon (`SOLID_TABS` in `crates/ui-egui/src/ribbon.rs`): Home, Solid,
  Visualize tabs, icons drawn in `icons.rs`, Italian and Chinese labels. Workspace switch in the QAT,
  status bar and WSCURRENT.

**Files (ACIS translator, `crates/solid/src/acis/*`, `crates/io/src/solid_acis.rs`)**
- AutoCAD's 3DSOLIDs open as editable solids from DXF 2000/2010/2018 and DWG 2000/2013/2018: SAT 400, ASM
  text 21500, SAB in the 2013+ data store. Volume and centroid match AutoCAD's MASSPROP to four decimals
  (tests in `crates/io/src/solid_acis/tests.rs`, drawings in `crates/io/tests/data/acad-solids/`).
- AutoCAD's LOFT and SWEEP (also along a helix) open as solids (NURBS faces, ACIS pcurves, procedural
  surfaces read from their caches).
- DraftCraft's solids save as real 3DSOLIDs: SAT 400 for 2000–2010, SAB 700 in ACDSDATA for 2013+.
  **Checked in AutoCAD 2027** for analytic solids (box, cylinder, cone, sphere, torus, frustum, box with a
  hole, rotated box) in DWG and DXF 2000, 2010, 2013 and 2018: AUDIT clean, SOLIDEDIT Check valid,
  MASSPROP equal.
- REGION opens as a DraftCraft region and saves as an AutoCAD REGION in every version. **Checked in
  AutoCAD 2027** both ways (MASSPROP, AUDIT, EXTRUDE).
- BODY holding a solid opens as a solid and saves as a BODY again.
- Solids the ACIS writer can't describe are saved in the *interim form* (a polyface mesh plus the exact body
  in an XRECORD, `crates/io/src/solid_file.rs`), which DraftCraft reopens as the solid.
- DXF no longer writes `$CTABLESTYLE` in the header; AutoCAD's variables dictionary is written and read.
- **Checked in AutoCAD 2027 on 2026-11-17** (43 files, every version, report summarised under A1): solids
  and regions written by DraftCraft, with colour, lineweight, linetype scale and transparency (except
  transparency in DWG 2000, see A1b); AutoCAD's own solids and regions opened and saved back unedited
  (kept byte for byte, `Foreign::acis`). The only failures are NURBS faces (A1) and A1b.

**Added in the `feat/solids-3d-finish` round (2026-11-17)**
- **A3 lumps:** an ACIS body of several lumps reads as one solid of several pieces
  (`to_bodies` in `crates/solid/src/acis/read.rs` joins the lumps of one body; `body::join`). Test
  `a_solid_of_separate_pieces_reads_as_one_body`. UNION of disjoint solids already gives one body with
  `solid_count() == 2`, written as 2 lumps.
- **A4 mirrors (reading):** a body transform with determinant < 0 is applied to the kernel body
  (`placed()` in `read.rs` returns the mirror matrix; `Body::transform` mirrors). Regions still refuse
  mirrored transforms (`transformed()`). No test against AutoCAD's drawing yet: `acad-solids/mirror-*`
  (from the AutoCAD session) needs its MASSPROP values (README of that session) and a test.
- **A12 legacy 3D in the 3D view:** `crates/render/src/wire3d.rs` gives each non-solid object its place in
  space (`placement()`: flat, lifted to one height, or a 3D wire with faces): lines and points with Z,
  3D polylines, 3DFACE, polyface meshes, helices, thickness (extruded with side faces), circles, arcs,
  ellipses and polylines in any OCS, block references with Z, rotation and arrays (recursive, capped).
  `view3d.rs` draws them; 3DFACE/meshes/thickness sides are filled and hide what is behind them. Test
  `objects_off_the_xy_plane_are_drawn_where_they_are`.
- **LINE takes 3D points** (`x,y,z`, `@dx,dy,dz`, JSON `[x,y,z]`): `Session.point_z` is kept per point.
- **C 3D transforms** (not behind `solids`; `crates/engine/src/cmd/modify3d.rs` + tests):
  3DMOVE (3M), 3DROTATE (3R), ROTATE3D, 3DSCALE, MIRROR3D, 3DALIGN (3AL), 3DARRAY (3A), each with JSON
  form, AutoCAD's prompts and keywords, icons and a place in the 3D Modeling Home ▸ Modify panel, Italian
  and Chinese labels. The geometry is `EntityKind::transform3` (`crates/doc/src/entity/transform3.rs`) on
  `Mat4` helpers in `crates/geom/src/mat.rs` (`rotation_about`, `mirror_plane`, `apply_normal`…):
  a transform that keeps XY level works on every kind (plan transform + heights); one that tilts XY moves
  lines, points, 3D polylines, faces, meshes, leaders, rays, solids (2D SOLID/TRACE), circles, arcs,
  ellipses and lightweight polylines into their new plane (extrusion + angles); the others are left as
  they were and the command says how many (`NotIn3d`).

---

## 2. How to work

### Build, run, test
- Run: `cargo run --release -p draftcraft --features solids -- --sample --control PORT` (AGENTS.md explains
  the control channel and `ui.screenshot`; for UI work always look at a screenshot).
- **Gates before every commit:** `cargo xtask ci` **and** `cargo xtask ci --solids`. Also
  `cargo check --target wasm32-unknown-unknown -p draftcraft-solid --features kernel`.
- Three tests fail only on macOS and are accepted there: `read_file_refuses_a_name_that_is_not_unicode`,
  `usage::non_unicode_output_names`, `thai_marks_stack_in_an_installed_font`.
  `mcp_connect::connect_to_closed_port_fails` can fail when the port it picks happens to be in use; it
  passes alone.
- Four AutoCAD test DXFs (`acad-solids/solids-basic-2000/2010/2018.dxf`, `solids-edit-2000.dxf`) can show
  as modified in a checkout because of line endings only. Don't commit them.

### Adding a command (checklist, every one of them)
1. A `CommandSpec` in `crates/engine/src/cmd/solids/<file>.rs`: id = AutoCAD's command name in lower
   case, label, menu path, AutoCAD's aliases, `params` doc, JSON `run`, `interactive` prompt machine that
   follows AutoCAD's prompt sequence and options (observe AutoCAD; never copy its help text).
2. Programmatic calls never open dialogs; JSON runs with defaults.
3. Tests in `crates/engine/src/cmd/solids/tests.rs`: the JSON form, the interactive form, refusal of bad
   input, all-or-nothing on several objects, and a hostile-input test where input is a number or a file.
4. A place on the ribbon (`SOLID_TABS` in `ribbon.rs`), in the panel where AutoCAD on Windows puts it, with
   an icon drawn in code in `icons.rs`.
5. Italian label in `crates/ui-egui/src/i18n/it.tsv`; menu entries also in `zh.tsv`.
6. `docs/solids.md` updated. CHANGELOG: solids are not in release builds yet, so solids-only features have
   had no CHANGELOG lines; a change that users of release builds see (file reading/writing, 2D) gets one.

### Rules that bite in this work
- **Never crash:** no `unwrap`/`expect`/`panic!`/`unreachable!`/indexing on input; checked arithmetic;
  cap loops and allocations (ACIS records, mesh sizes, lump/face counts); every crash fix with a test.
  Kernel calls go through the facade, which turns kernel errors into `SolidError`.
- **Clean-room:** AutoCAD is observed only from the outside. Never read anything inside an Autodesk
  install, never commit screenshots of AutoCAD, never copy its icons, materials, visual style definitions,
  render presets, help text. DWG/DXF files saved by AutoCAD are fine as test data, each with a row in
  `ATTRIBUTION.md` (`cargo xtask assets` checks it). File formats come from public specs (Autodesk's DXF
  Reference, ODA's DWG spec, Spatial's published ACIS record layouts) and from the files themselves.
- **No GPL code**, not even reading it: no LibreDWG, LibreCAD, QCAD, FreeCAD, SolveSpace, OpenCASCADE.
- **Layers:** only `draftcraft-solid` names `solidcore*` and `cadmpeg*`. Nothing below L5 uses egui.

### Checking against AutoCAD
The owner has AutoCAD 2027 and runs AutoCAD checks; ask them for one when a step below says "check in
AutoCAD". Give them files and what to compare:
- `DRAFTCRAFT_ACIS_OUT=dir cargo test -p draftcraft-io --features solids write_files_for_autocad -- --ignored`
  writes the check drawings (extend that test with what you add).
- In AutoCAD: open each file, note any message, AUDIT, `SOLIDEDIT` ▸ Body ▸ Check on each solid, MASSPROP
  (volume, centroid, bounding box) compared with DraftCraft's MASSPROP; for new commands, the same object
  made in AutoCAD saved as DWG/DXF 2000, 2010, 2018 as test data.
- The other direction: AutoCAD-made drawings of the new object type go into
  `crates/io/tests/data/acad-solids/` with their MASSPROP in a README, and a test that opens them.

---

## 3. Everything that is missing

Each item says what AutoCAD does, what DraftCraft has, what to build and what kernel support exists
(solidcore-ops at `ce5c6e9` has, among others: `extrude`, `revolve`, `sweep_placed`, `sweep_controlled`,
`sweep_stations`, `sweep_two_rails`, `screw_sweep`, `loft`, `loft_rails`, `loft_to_point`, `loft_blend`,
`thicken`, `offset_faces`, `offset_sheet`, `remove_faces`, `draft`, `imprint`, `split_body`,
`split_body_by_sheet`, `split_faces`, `split_face_by_curves`, `stitch`, `extend_sheet`, `fillet_sheets`,
`network`, `transform`, `check`/`check_solid`/`validate`; `solidcore-step` reads and writes STEP).
Wrap whatever you use in `draftcraft-solid`'s facade first, with its own tests.

### A. File compatibility (highest priority: the owner's first requirement)

**A1. NURBS faces written by DraftCraft don't load in AutoCAD (checked 2026-11-17).** Analytic solids
pass everywhere. AutoCAD's LOFT and SWEEP from `solids-free-2018.dwg`, moved +1000 X in DraftCraft and
saved (`dc-free-*`, made by the ignored test `write_files_for_autocad` in
`crates/io/src/solid_acis/tests.rs`), fail in all 8 versions:
- SAT (DWG/DXF 2000, 2010): AutoCAD prints `Error Code Number is 75004`. The loft loads but SOLIDEDIT
  Check says it is not a valid ShapeManager solid (MASSPROP 175684.1039 against 175685.1346). The sweep
  never loads: the DXF keeps an empty 3DSOLID ("ASM body missing"), DWG 2000 needs RECOVER (which deletes
  it) and DWG 2010 drops it without saying so.
- SAB (2013, 2018): neither solid loads ("ASM body missing", empty bounding box).

Diagnosis, made by comparing our SAT with AutoCAD's own for the same loft and sweep
(`solids-free-2000.dxf`). A checker evaluated every coedge's pcurve on its spline surface against its
edge (unscramble the DXF groups 1/3 with `c → 159 − c`, split on `#`, de Boor on the knots with the first
and last repeated once more). Its findings:
1. **Pcurves aren't on the edge's parameter.** ACIS needs `S(pcurve(t)) = edge_curve(t)` (reversed
   coedges use `−t`, as AutoCAD's knots `-40 … -0` show). Ours lie on the right circle but at another
   angle: up to 0.01 rad, 0.47 units, on the loft's circle edges (AutoCAD's: 1.2e-4). Cause: the STEP
   pcurve from solidcore is parametrised along the surface's u, and `write.rs` maps it to the ACIS edge
   parameter linearly; a circle's angle is not linear in a loft's u. Fix: reparametrise each pcurve on
   a spline face. Sample the edge at its own parameter, find the pcurve parameter of each sample
   (1D Newton on |S(P(s)) − E(t)|), and refit a 2D B-spline in t. Write its real deviation as the
   pcurve's fit tolerance (we write 0).
2. **Our surfaces are not AutoCAD's.** Read from the 2018 DWG (procedural loft/sweep caches), they come
   back as cubic patches with interior knots of multiplicity 3 (C0 in parameter, listed in the C0
   discontinuity list). They are up to 4e-4 off the original circle. AutoCAD's own 2000 loft has simple
   knots (C2). ShapeManager may reject C0 knots inside a face: if (1) alone doesn't fix the loft, remove
   the knots (they are geometrically smooth) before writing.
3. **The sweep's seam and closed edges are written differently.** AutoCAD writes a periodic surface's
   seam edge as `intcurve-curve { parcur … }` (a curve given on the surface), with
   `pcurve $-1 1 $<intcurve> 0 0` and `pcurve $-1 -1 $<intcurve> -6.28… 0` pointing at it. It writes the
   closed circle edges' pcurves as `nubs 1 periodic`. We write an `exactcur` approximation with two free
   `exppc` pcurves `open`, and their ends miss the vertex by 1.8e-4. Write the seam and the closed edges
   as AutoCAD does.
4. In SAB both fail, so also check the SAB tail after a spline's discontinuity lists (`Tok::Sab` in
   `acis/model.rs`) once SAT works.

**Quick and exact for the common case: done 2026-12-03, SAT and SAB (`acis::retransform_sat`, `acis::retransform_sab`, `solid_acis::moved_sat`).** A solid read from AutoCAD and then moved or turned keeps AutoCAD's faces, edges and surfaces; only the body's transform record changes, or one is added (tests `a_moved_autocad_solid_keeps_autocads_geometry_and_moves_its_transform`, `a_moved_autocad_solid_keeps_autocads_sab_and_moves_its_transform`, `crates/solid/src/acis/retransform.rs`). Still rewritten: scaled, mirrored or stretched solids, SAT in the newer ACIS forms (2004–2010 files written by AutoCAD with history fields), and SAB with eight-byte references. Needs an AutoCAD check of a moved loft and sweep in every version (`dc-free-*`). Original plan:

**Quick and exact for the common case (do this first):** a solid read from AutoCAD and then only moved,
rotated, mirrored or uniformly scaled has the same body and a new `placement`. Today `unchanged()` in
`crates/io/src/solid_acis.rs` then drops AutoCAD's ACIS and rewrites the geometry (and hits the bugs
above). Instead, keep AutoCAD's data and set the body's transform:
- SAT: the body record is record 0 (`body $-1 $lump $wire $transform #`). AutoCAD writes
  `transform $-1 r11 r12 r13 r21 r22 r23 r31 r32 r33 tx ty tz scale rotate|no_rotate reflect|no_reflect
  no_shear #`. Rows are the images of the axes (row vectors: `p' = p·A·scale + t`), seen in
  `acad-solids/mirror-2000.dxf` and `history-2000.dxf`.
  - Compose with an existing transform, or append a new record and point the body at it.
  - Bump the record count in the header line (`400 87 1 0`).
- SAB: cadmpeg frames records with byte offsets (`sab::Record { offset, len }`). Patch the body's
  transform `Ref` (tag 0x0c, i32) in place and insert the transform record before the end marker. The
  ignored test `dump_sab` writes AutoCAD's SAB to files so you can copy its exact token layout
  (`DRAFTCRAFT_SAB_IN=mirror-2018.dxf DRAFTCRAFT_SAB_OUT=/tmp/x cargo test -p draftcraft-io --features
  solids --lib dump_sab -- --ignored`).
- Read the result back in a test (volume and centroid moved), then check it in AutoCAD: the `dc-free`
  files must then pass.

Then fix 1–4 for solids whose geometry DraftCraft changed (booleans, fillets on NURBS bodies, and
DraftCraft's own SWEEP/LOFT when they exist), and run the same AutoCAD check again.

**A1b. Transparency lost in DWG 2000.** `dc-props-2000.dwg` opens with colour, lineweight and linetype
scale right but no transparency (no group 440; LIST shows none). The DXF 2000 of the same drawing keeps it,
and so do DWG 2010, 2013 and 2018. DWG 2000 has no transparency field. Observe how AutoCAD itself saves an
object with transparency as DWG 2000: likely as xdata under an application of its own; if so, write and
read that.

**A2. DWG 2004–2010 solids stored as SAB.** AutoCAD-made test drawings `acad-solids/sab-2004.dwg`,
`sab-2007.dwg`, `sab-2010.dwg` (and `sab-2000.dxf`, `sab-2018.*`) were made on 2026-11-17 by the AutoCAD
session (its README holds their MASSPROP values). `modeler()` in `crates/io/src/dwg/entities.rs` reads only SAT
text before 2013 (`bs != 1` → not read). AutoCAD 2004–2010 DWGs can hold binary SAB (modeler format 2)
right after the entity header up to the end marker. Read it into the same path as the 2013+ data store,
with caps on its size, and add AutoCAD-made DWG 2004/2007/2010 test drawings. Check whether DraftCraft
should also write SAB there (what AutoCAD writes when saving as 2004/2007/2010; observe its files).

**A3. A 3DSOLID or BODY with several separate lumps.** *Reading done (section 1).* Still open: SOLIDEDIT
Body ▸ seParate, a test against AutoCAD's `acad-solids/lumps-*`, and a check in AutoCAD of a DraftCraft
UNION of disjoint solids. Original note: refused and kept as saved ("several separate
solids"). AutoCAD allows one 3DSOLID made of disjoint pieces (UNION of two apart boxes, SOLIDEDIT
Separate undoes it). Make the body type hold several lumps (check how solidcore's body/record represent
it), read and write them (the writer already lays out lumps for regions), and make UNION of disjoint solids
produce one 3DSOLID as AutoCAD does.

**A4. Mirrored ACIS transforms** (determinant < 0): *reading done for solids (section 1); still to do:
regions, the test against `acad-solids/mirror-*`, and keeping AutoCAD's data under MIRROR/MIRROR3D
(A1's body transform).* Was: refused in `crates/solid/src/acis/read.rs` (`a mirrored or
flattened body (not read yet)`). AutoCAD writes them after MIRROR/MIRROR3D. Apply the reflection by
reversing face senses, and on write, decide whether to bake mirrors into the geometry or write the
transform as AutoCAD does (observe its files).

**A5. ACIS geometry still refused on read:** conical helix (`apex_factor ≠ 0`); pcurves with
`wrapper_reversed`; other procedural curves and surfaces (offset curves/surfaces, intersection curves,
`off_int_cur`, `rb_blend` / blend surfaces of AutoCAD's FILLETEDGE on curved faces, `taper` surfaces of
SOLIDEDIT Taper, `skin_spl_sur`/`net_spl_sur` if they appear). Read each from its approximation cache as
`read/legacy.rs` does for `loft_spl_sur`/`sweep_sur`. Make AutoCAD drawings that contain each (fillet on a
cylinder edge, tapered face, offset face, conical helix sweep, PRESSPULL on a curved face) and test.

**A6. REGIONs not on the XY plane, or with ellipse/spline edges.** Kept as saved today. DraftCraft regions are
2D (XY, lines and arcs): either give `Region` an elevation/normal (OCS) and curved edges, or open such a
region as a planar sheet solid/surface. AutoCAD makes regions in any UCS.

**A7. BODY written by DraftCraft:** not checked in AutoCAD (AutoCAD has no command that makes one; use a
BODY read from a file and saved back). Also BODY that is a sheet or wire: kept as saved.

**A8. Solid history (`ACSH_*` objects, `AcDbShHistory`, SOLIDHIST, `350` link on the 3DSOLID).** Dropped
today (written as `350 0`). In AutoCAD a primitive keeps its type and dimensions (Properties shows Box
Length/Width/Height and editing them resizes it), and with SOLIDHIST=1 a boolean keeps its operands.
Minimum: record the primitive's type and parameters on DraftCraft solids (in `Solid3d`) and write/read
AutoCAD's history objects for primitives so Properties and grips work in both programs. Then boolean
history. Until then, at least keep foreign history objects linked to the solid if the body is unchanged.

**A9. Face/edge colours and materials.** ACIS attributes (colour per face from SOLIDEDIT Color Faces,
`persubent-acadSolidHistory-attrib`, material per face) and MATERIAL objects are not carried. Read them
into the body (per-face colour/material), draw them, write them back.

**A10. Surface entities.** PLANESURF, NURBSURF, EXTRUDEDSURFACE, LOFTEDSURFACE, SWEPTSURFACE,
REVOLVEDSURFACE (DXF `SURFACE` subclasses, ACIS sheet bodies plus their creation parameters). Need a
surface entity in `draftcraft-doc` (sheet body + placement + look + the associative parameters AutoCAD
stores), reading/writing in DXF/DWG all versions, drawing in the 3D view. Today they are kept as foreign
data and not drawn in 3D.

**A11. MESH (subdivision mesh).** The `MESH` entity (vertices, faces, edges, crease data, smoothness level)
is not modelled: read, draw (with its smoothing levels), write, in every version.

**A12. Legacy 3D entities in the 3D view.** *Done (section 1).* Still open: text, mtext and hatches
in planes other than XY (drawn only when their normal is +Z), MLINE/dimensions with elevation,
polygon meshes with smoothing, and an AutoCAD comparison with `acad-solids/legacy3d-*`. Original note: The 3D view draws every non-solid object flattened onto Z = 0
(`crates/ui-egui/src/canvas/view3d.rs`, `to3(0.0)`): 3DFACE, polyface and polygon meshes, 3D polylines,
lines and points with Z, elevation, thickness (extruded 2D objects), OCS of arcs/circles/polylines in
other planes, blocks inserted with Z are all wrong in 3D. Draw them at their real 3D positions (and fill
3DFACE/meshes as faces with hidden-line removal), exactly as AutoCAD's 3D views show them.

**A13. STEP, IGES, STL.** *STEP done* (`STEP-SUPPORT.md`, `docs/solids.md` "STEP files"): OPEN, IMPORT and
EXPORT of STEP (AP203/AP214/AP242) through `solidcore-step` behind `draftcraft_solid::step`, with assemblies,
units and colours. Still open: the products' names on the solids (needs a registered APPID for DraftCraft's
STEP data, or blocks that can tilt: then assemblies can become block references), per-face colours (A9),
AP242 tessellated models (needs a mesh entity, A11), IGES, and STLOUT/3DPRINT from the display mesh.

**A14. Round-trip report.** The `roundtrip` comparator (`crates/io/src/roundtrip*`) should report solids,
regions and bodies that stay foreign (kept as saved) as such, so the gaps above show in corpus runs.

### B. Solid modelling commands that don't exist

All need the checklist of section 2.

- **POLYSOLID** (wall-like solid along lines/arcs; Height, Width, Justify, Object option on existing 2D).
- **PYRAMID** (sides, inscribed/circumscribed, top radius, axis endpoint) — add to Primitive panel next to BOX…
- **HELIX** exists as a 2D/3D curve entity; make sure it is usable as a SWEEP path.
- **SWEEP** (profiles along a path: Alignment, Base point, Scale, Twist, Bank; profiles can be open → surface).
  Kernel: `sweep_placed` / `sweep_controlled`, `screw_sweep` for helices.
- **LOFT** (cross sections, Guides, Path, Cross sections only with ruled/smooth/normal/draft settings; open
  sections → surface). Kernel: `loft`, `loft_rails`, `loft_to_point`, `loft_blend`.
- **PRESSPULL** (click inside a bounded area or on a face; extrude/cut by dragging or typing; multiple).
  Needs face picking (D1) and the "bounded area" detection that BOUNDARY/HATCH already do in 2D.
- **THICKEN** (surface → solid). Kernel: `thicken`. Needs surfaces (A10).
- **EXTRUDE** missing options: Direction, Path, Mode (solid/surface), extrude of faces; extrude of open
  profiles into surfaces.
- **REVOLVE** missing options: object as axis, X/Y/Z axis, start angle, Reverse, Mode surface.
- **INTERSECT/UNION/SUBTRACT:** union of disjoint solids into one (A3); boolean with surfaces.
- **SLICE** missing options: Surface (slice by a surface), Object (by a circle/arc/2D polyline plane),
  View, Zaxis, 3points as AutoCAD names them.
- **FILLETEDGE / CHAMFEREDGE** options: Chain, Loop, Radius/Distance by expression, multiple radii; the
  preview while choosing.
- **SOLIDEDIT, everything except Shell** (only Shell exists; others say "not available yet"):
  - Face: Extrude (`offset_faces`/`extrude`), Move, Rotate, Offset (`offset_faces`), Taper (`draft`),
    Delete (`remove_faces`), Copy (to a region/body/surface), coLor.
  - Edge: Copy (to lines/arcs/splines), coLor.
  - Body: Imprint (`imprint`), seParate solids (A3), Shell (exists), cLean, Check (`check_solid`).
  - Undo inside the command.
- **IMPRINT** (as its own command), **OFFSETEDGE** (offset a face's edges as a 2D object on that face),
  **XEDGES** (wireframe geometry from a solid's edges).
- **CONVTOSOLID, CONVTOSURFACE, CONVTOMESH, CONVTONURBS** (polylines/circles with thickness, meshes,
  regions, surfaces).
- **INTERFERE**: the AutoCAD dialog's options (nested selection, check pairs within a set, zoom to pair).
- **MASSPROP**: write the results to a `.mpr` file option.

### C. 3D transforms

*3DMOVE, 3DROTATE, ROTATE3D, 3DSCALE, MIRROR3D, 3DALIGN and 3DARRAY exist (section 1).* Still open:
- The **gizmos** (move/rotate/scale, drawn in code), axis/plane constraint, gizmo relocation, shown when
  a solid is selected in a 3D visual style (DEFAULTGIZMO). Today the commands take points, keywords and
  numbers only.
- Options not there yet: MIRROR3D Object/Last/Zaxis/View, ROTATE3D Object/Last/View, 3DALIGN Copy is
  there but not the scale question, 3DARRAY polar uses the middle of the objects' extents (at Z 0) when
  items are not rotated.
- **Kinds that can't leave the XY plane yet** (`NotIn3d` in `transform3.rs`): text, mtext, attribute
  definitions, block references, dimensions, multilines, multileaders, hatches, splines, helices,
  regions, images, wipeouts, tables, tolerances. Block references need an insert normal (OCS); regions
  need A6.
- **ARRAYRECT/ARRAYPOLAR/ARRAYPATH** with Levels and Z spacing.
- **ALIGN** in 3D with solids and Z.
- **COPY/MOVE/STRETCH and every drawing command with 3D points**: LINE takes `x,y,z` now; CIRCLE, ARC,
  PLINE, COPY, MOVE… still drop the Z of a typed point (they read `Input::Point`, 2D, and ignore
  `Session.point_z`). Points picked on faces/edges need E3.

### D. Working with parts of solids

- **D1. Sub-object selection:** Ctrl+click picks a face, edge or vertex (and history sub-objects);
  selection filters (no filter / vertex / edge / face / history) on the ribbon; highlight of the hovered
  sub-object; Ctrl+drag window selection of sub-objects.
- **D2. Grips on solids:** today a solid's grip only translates it (`crates/engine/src/grips.rs`). AutoCAD
  shows grips per primitive (box: corner and face-centre arrows that change length/width/height; cylinder:
  radius and height; cone: base radius, top radius, height; sphere: radius; torus; wedge; pyramid; extrusion
  height and taper) and grips on sub-objects (move/rotate/scale a face, edge or vertex). Needs primitive
  history (A8).
- **D3. Properties palette for solids:** solid type, history (Record/Show), dimensions of the primitive
  (editable), volume (read only), material, and for faces/edges when sub-objects are selected.
- **D4. Sub-object editing with the gizmos:** move/rotate/scale a face, edge or vertex (C + D1).
- **D5. LIST / ID / DIST in 3D:** LIST on a solid shows what AutoCAD shows (type, layer, bounding box,
  history); DIST and ID report Z and work with 3D snaps.

### E. Working in 3D (the drawing environment)

- **E1. The UCS command does not exist** (only the named UCS table, `d.ucss`, is kept). AutoCAD's UCS:
  World, Previous, Origin, Face, Object, View, X/Y/Z rotation, Z axis, 3 points, Named (save, restore,
  delete), the UCS icon in 3D, UCSMAN, PLAN of the current UCS, the UCS grips on the icon. Every command
  must work in the current UCS (2D drawing commands draw in the UCS's XY plane; typed coordinates are UCS
  coordinates; ELEV/elevation). This is a big change in the engine: plan it carefully and test it widely.
- **E2. Dynamic UCS (DUCS, F6):** while a drawing command runs, the UCS follows the planar face under the
  cursor.
- **E3. 3D object snaps (3DOSNAP, F4):** zvertex, zmidpoint, zcenter (of a face), zknot, zperpendicular,
  znearest; and the 2D snaps (endpoint, midpoint, center, quadrant…) working on solid edges and on 3D
  objects in the 3D view, with the snap markers drawn there; object snap tracking in 3D.
- **E4. Point input in the 3D view:** today a point prompt gives the point on the XY plane only. Use the
  current UCS plane, faces under the cursor (with DUCS), snaps, and typed `x,y,z`/`@dx,dy,dz`/cylindrical
  and spherical coordinates.
- **E5. Perspective projection** (PERSPECTIVE variable, ViewCube menu Parallel/Perspective), field of view
  / lens length; **CAMERA** objects (create, list, view through, camera glyphs); **3DWALK / 3DFLY**,
  **3DDISTANCE, 3DSWIVEL, 3DZOOM, 3DPAN**, continuous orbit (3DCORBIT), free orbit (3DFORBIT), orbit
  about the selection or a pivot, **3DCLIP** (front/back clipping), **DVIEW** in 3D (it exists, check it),
  **VIEW** saving/restoring 3D views (named views with direction, visual style, background).
- **E6. Several viewports in 3D:** a 3D view, visual style and UCS per tiled model viewport (VPORTS
  exists but the 3D view belongs to model space only), and per layout viewport (VPOINT/visual style inside
  a paper-space viewport, plotting it).
- **E7. Selection in the 3D view:** window and crossing selection (rectangle and lasso) in 3D, cycling
  through overlapping objects, selection of 2D objects at their real Z.
- **E8. Commands in non-plan views:** every 2D command (LINE, CIRCLE, MOVE, COPY, ROTATE, TRIM…) used
  while the 3D view is on works in the current UCS with picks in 3D, as in AutoCAD.

### F. Sections and drawings from the model

- **SECTIONPLANE** (section object: plane, slice, boundary, volume states; jogs), **LIVESECTION**
  (live cut display), **GENERATESECTION / SECTIONPLANETOBLOCK** (2D/3D section blocks with hatching and
  settings), **SECTIONSPINNER** etc. Save the SECTIONOBJECT entity and its settings objects in DXF/DWG.
- **SOLVIEW, SOLDRAW, SOLPROF** (layout viewports with hidden/visible profile layers).
- **VIEWBASE, VIEWPROJ, VIEWSECTION, VIEWDETAIL, VIEWEDIT, VIEWUPDATE** (model documentation: drawing
  views in layouts that update when the model changes; their objects in DXF/DWG).
- **FLATSHOT** dialog options (foreground/obscured lines colour and linetype, insert as block vs. export
  to file, tangential edges). Today: lines/arcs/circles with optional HIDDEN linetype.
- **HIDE** and shade plot: plotting a 3D viewport "As displayed", "Wireframe", "Hidden", "Conceptual",
  "Realistic", "Rendered" from a layout (Output ▸ Plot and PUBLISH, PDF and raster outputs).

### G. Visualization

- **G1. Visual style details:** the styles exist; missing are VISUALSTYLES (the manager palette with face,
  edge, lighting, environment settings), user-defined styles saved in the drawing (`VISUALSTYLE` objects in
  DXF/DWG, read and written), Sketchy, edge jitter/overhang, silhouette width, isolines on curved faces,
  facet smoothness (FACETRES/VIEWRES equivalents), backgrounds (solid, gradient, image, sun & sky).
- **G2. Materials:** MATERIALS browser and editor, attaching materials to objects, faces and layers
  (MATERIALATTACH, MATERIALASSIGN), material mapping (MATERIALMAP), `MATERIAL` objects in DXF/DWG. Our own
  material library only (never Autodesk's).
- **G3. Lights and sun:** POINTLIGHT, SPOTLIGHT, DISTANTLIGHT, WEBLIGHT, default lighting, SUNPROPERTIES,
  GEOGRAPHICLOCATION, light glyphs, `LIGHT` entities and `SUN` object in files.
- **G4. RENDER:** render window, render presets (our own), render to file, shadows in the viewport.
- **G5. A GPU path** for the 3D view (wgpu exists in the egui stack): the CPU painter will not handle large
  models. The advisory's acceptance target (10,000 faces smooth, also in the browser) has never been
  measured; measure and meet it.

### H. Surface and mesh modelling (the Surface and Mesh ribbon tabs are absent)

- **Surfaces:** PLANESURF, SURFNETWORK (`network`), SURFBLEND, SURFPATCH, SURFOFFSET (`offset_sheet`),
  SURFFILLET (`fillet_sheets`), SURFEXTEND (`extend_sheet`), SURFTRIM, SURFUNTRIM, SURFSCULPT (`stitch` +
  solid), SURFEXTRACTCURVE, NURBS surface control-vertex editing (CVSHOW, CVHIDE, CVADD, CVREMOVE,
  CVREBUILD, 3DEDITBAR), SURFACEASSOCIATIVITY, SURFACEMODELINGMODE. Needs A10.
- **Mesh:** MESH primitives (box, cone, cylinder, pyramid, sphere, wedge, torus), MESHSMOOTH,
  MESHSMOOTHMORE/LESS, MESHREFINE, MESHCREASE/UNCREASE, MESHSPLIT, MESHEXTRUDE, MESHMERGE, MESHCAP,
  MESHCOLLAPSE, MESHSPIN. Needs A11.
- **Legacy surfaces:** 3DFACE, 3DMESH, PFACE, RULESURF, TABSURF, REVSURF, EDGESURF, EDGE (visibility),
  SURFTAB1/SURFTAB2. The entities 3DFACE and polyface mesh exist in the document; the commands don't.
- **Ribbon:** add the Surface and Mesh tabs, and the panels left out of the 3D Modeling workspace
  (Coordinates, Model Viewports, Selection with sub-object filters, Lights, Materials, Render, Camera) as
  their commands land. Each with drawn icons and translations.

### I. Platform and quality

- **I1. Solids in the browser:** `draftcraft-web` has no `solids` feature because on wasm a kernel panic
  aborts the app (`catch_unwind` doesn't work there). Find or get a panic-free path in solidcore (or
  validate inputs so the kernel's panicking paths are unreachable, fuzz-tested), then turn `solids` on
  for the web build and pass `cargo xtask wasm`.
- **I2. Releases:** decide with the owner when `solids` goes into release builds (`release.yml`), then add
  CHANGELOG lines for the 3D features.
- **I3. Robustness:** fuzz the ACIS reader with hostile SAT/SAB (there are `hostile_*` tests; extend them
  to every new record kind), and every new command with degenerate input (zero size, coincident points,
  self-intersecting profiles, huge counts).
- **I4. Performance:** opening drawings with thousands of solids, booleans on large bodies, the hidden-line
  FLATSHOT on many solids; profile and set limits that report instead of hanging.
- **I5. Undo:** every 3D command and view change behaves with UNDO as AutoCAD's does (view changes are not
  undone today, as in AutoCAD; check 3D edits group correctly).
- **I6. MCP / control channel:** expose the 3D view (direction, style) and solid info through MCP so agents
  can drive and check 3D work (`crates/mcp`), and document it.

---

## 4. Suggested order

1. **A1** quick part (keep AutoCAD's ACIS under a body transform), then the NURBS writer fixes,
   **A1b**, **A2** (DWG 2004–2010 SAB, drawings now exist), tests for **A3**/**A4** against the new
   AutoCAD drawings: file compatibility first, as the owner asked.
2. **E1–E4** (UCS, DUCS, 3D snaps, 3D point input in every command) and the rest of **C** (gizmos, the
   kinds that can't tilt yet).
3. **A5/A6/A9/A10/A11** with the new AutoCAD drawings (`procsurf`, `regions-ucs`, `facecolor`,
   `surfaces`, `mesh`, `history`).
4. **D1–D3** (sub-objects, grips, Properties) with **A8** (primitive history).
5. **B**: PRESSPULL, SWEEP, LOFT, POLYSOLID, PYRAMID, the rest of SOLIDEDIT, then the remaining options.
6. **A13** STEP/STL, **A5**/**A6**/**A9** remaining ACIS cases.
7. **E5–E8** (perspective, cameras, viewports), **F** (section objects, drawing views), **G**
   (visual style manager, materials, lights, render, GPU), **A10/A11/H** (surfaces, meshes), **I**.

After each step: gates green, `docs/solids.md` updated, this file updated (move done items to section 1),
commit and push to `3D`.
