# DraftCraft 3D roadmap

The record of DraftCraft's 3D work: what is built, what is left, and how to pick it up. **Update it with
every 3D pull request**: add the PR to the log, move finished items out of "Left to build", and change
"Where we are" if it moved.

- This is the only 3D roadmap: it replaces `handoff.md`, `3D-dev-state.MD`, `STEP-SUPPORT.md` and
  `DWG-support-3d.md`. The full list of what's missing compared with AutoCAD is Appendix B; how the 3D code
  works is `docs/solids.md`; the rules are `AGENTS.md` (they outrank both).
- **Each pull request carries this file updated as if it were merged**, so every PR replaces the same
  document and the newest merged one is the record.
- Last updated: 31 Dec 2026, with the fixes for issues #217, #237 and #238 (on DraftCraft 3.7.0).

## Where we are

- **Released:** 3D shipped in **v3.0.0** (PR #103). Solids are on in the desktop builds (macOS, Windows,
  Linux); the web build stays 2D.
- **Branch model:** the `3D` branch came back to `main` in PR #100. 3D fixes now go to `main` through
  draft pull requests, one per fix, merged by the owner in ascending number. Each new branch starts on top
  of the previous open PR so they merge cleanly in order.
- **Kernel:** solidcore, pinned at `5dc40ae` (25 December 2026, `Cargo.toml`). Only `crates/solid` names it
  (`cargo xtask layers`).
- **Test sets** (customer files, kept outside the repository; only counts go in reports):
  - DSTV NC1: 705 of 705 in one set; 13,555 of 13,575 in the large set.
  - STEP: **all 159** open (75 before PR #105, 124 in v3.6.1), and all of them open again from our own saved copy.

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
- 3D view: the Solid and Visualize tabs show in 2D Drafting too (right after Home); VPOINT and presets, 3DORBIT, PLAN, the ViewCube, visual styles (VSCURRENT), 3D object snaps
  (3DOSNAP, F4), ZOOM Extents fits a 3D view. The ViewCube works from the plan view too: a click or drag on it enters a 3D view.

**Files**
- AutoCAD 3DSOLID and BODY in DWG and DXF: SAT read and written; SAB read (DWG 2004–2010 and 2013+);
  a moved AutoCAD solid keeps AutoCAD's own geometry (only its transform changes).
- STEP: OPEN, IMPORT and export with assemblies, colours and units; spline edges on spline faces traced;
  solids whose edges miss their corners by a few microns healed instead of refused.
- DSTV NC1 steel parts: rolled profiles open and import as parts that hold their solid (`docs/parts.md`);
  plates open flat, on the cutting layers.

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
| #107 | This roadmap; the older 3D handoffs folded into it and removed |
| #197 | STEP: traced pcurves end exactly at their edge's end, so their knots stay in order (118 → 122) |
| #112, #113, #115 | PRESSPULL height by click; ViewCube works from the plan view; 3.0.1 |
| next | 3D interface plan, step 1: the Solid and Visualize tabs in 2D Drafting |
| next | 3D interface plan, step 2: Home tab shows Sweep, Loft, Cone, Subtract, Intersect, Chamfer Edge |
| next | 3D interface plan, step 3: middle double-click fits the model in a 3D view |
| next | 3D interface plan, step 4a: hover highlight in the 3D view |
| next | 3D interface plan, step 11: UCS X, Y, ZAxis and Face tilt the UCS (E1 in part: drawing in a tilted UCS, DUCS and the UCS icon in 3D are still to do) |
| next | 3D interface plan, step 12: a running command's rubber band and preview are drawn in the 3D view |
| next | 3D interface plan, step 13: the axes icon in the 3D view follows the current UCS |
| next | 3D interface plan, step 14: PLAN looks at the current UCS (option World for the plan view); the 3D view gains an `up` direction |
| next | 3D interface plan, step 15: drawing on a tilted UCS in a 3D view (LINE, CIRCLE, ARC, ELLIPSE, POINT, RECTANG, POLYGON run in the UCS's own coordinates and what they add is moved onto its plane; PLINE and the modify commands are still to do) |
| next | 3D interface plan, step 16: Dynamic UCS (F6, UCSDETECT): the solid face under the cursor is the drawing plane until the first point |
| next | 3D interface plan, step 17: the height of a box, wedge, cylinder or cone is pointed at in the 3D view (a vertical gizmo and ghost footprint) |
| next | 3D interface plan, step 18: edge and face prompts (FILLETEDGE, CHAMFEREDGE, SOLIDEDIT faces, UCS Face, PRESSPULL) light up the part under the cursor in the 3D view |
| next | 3D interface plan, step 19: free orbit (3DFORBIT, Shift+Ctrl+middle): the view turns over the poles, keeping its own up (`View3d::free_orbited`); perspective is still to do |
| next | 3D interface plan, step 20: the roadmap says what the 3D interface still lacks (perspective, several 3D viewports, lasso, PLINE and modify commands on a tilted UCS, a GPU path) |
| next | 3D interface plan, step 21: perspective (PERSPECTIVE, Visualize ▸ Views): the 3D view has an eye; a ray for each screen point, near-plane clipping and a 1/z depth buffer in the painter; orbit, pan, zoom, picking and Dynamic UCS follow it (E5) |
| next | 3D interface plan, step 23: the ViewCube's shortcut menu chooses Parallel or Perspective Projection |
| next | 3D interface plan, step 24: LENSLENGTH: a perspective view's lens in millimetres (35 mm camera, 50 mm default), `View3d::lens`; the eye stands lens / 24 heights from the focal plane |
| next | 3D interface plan, step 25: lasso selection in the 3D view: press and drag on empty space draws a lasso (PICKAUTO bit 4), window when dragged rightwards first, crossing when leftwards; a straight drag is the rectangle |
| next | 3D interface plan, step 26: PLINE, MOVE, COPY, ROTATE, SCALE and MIRROR on a tilted UCS in a 3D view: points in the UCS's own coordinates; PLINE keeps its polyline on the UCS plane as it grows (`Session::reshape_entity`), the modify commands' transform is conjugated by the UCS (`Session::in_run_ucs`) |
| next | 3D interface plan, step 27: several 3D viewports: each model tile (VPORTS) keeps its own 3D view or plan view (`ModelTiles::views3d`); the tiles that are not current paint the model in their view (`view3d::paint_tile`) and a click makes one current |
| next | 3D files, step 28: ACIS pcurves on their edge's parameter (A1 fix 1): refitted where STEP's strays, fit tolerance written |
| next | 3D interface plan, step 29: the CPU painter measured at 10,000 faces (G5): 1 ms Wireframe, 4 ms Realistic, 25 ms Hidden and Conceptual; the edges' hidden-line pass is what a GPU path must take over first |
| next | 3D interface plan, step 30: a solid's outline seen from above in the plan view (`Solid3d::plan_outline`: a sphere showed nothing and ZOOM Extents left it out); silhouettes in Hidden no longer hidden by their own facets beside the rim |
| next | 3D interface plan, step 31: each model tile's 3D view in the drawing file (`VportTile::view3d`, `TileView3d`): DXF/DWG VPORT direction 16, target 17, centre 12, height 40, lens 42, twist 51, perspective 71, render mode 281 and the visual style by name in DraftCraft xdata; saved as shown (`shown_vports`), shown again on opening (`restore_views`); other programs' 3D VPORT records read too. `VisualStyle` moved to the doc crate |
| next | 3D interface plan, step 32: OFFSET, TRIM, EXTEND, FILLET, CHAMFER, STRETCH, BREAK, LENGTHEN, JOIN on a tilted UCS (`cmd::FLAT_IN_UCS`, `flat.rs`): for each step the objects parallel to the UCS are taken into its coordinates and put back after it, unchanged ones as the very same objects; objects across the plane take no part. ZOOM Extents in a 3D view frames objects off the XY plane where they are (`each_model_point` follows `wire3d::placement`). Still to do: their previews between steps (left out on a tilted UCS, as they are worked out in world coordinates) |
| next | 3D files, step 33: no C0 knots inside spline faces written as ACIS (A1 fix 2, `acis/knots.rs`): each interior knot loses every repeat that leaves the surface where it was (knot removal, within 1e-9 of its size); AutoCAD's loft and sweep go from triple knots (C0) to double (C1), and a real crease keeps its knots |
| next | 3D interface plan, step 34: the move, rotate and scale gizmos in the 3D view (C, in part; `canvas/view3d/gizmo.rs`, DEFAULTGIZMO and `defaultgizmo.*`): on the selection at the Command prompt, lined up with the UCS; axis, plane and view-plane moves, rings, uniform scale, by drag or click-move-click, running 3DMOVE, 3DROTATE and 3DSCALE. The Solid tab's Modify and Selection panels (3D tools in 2D Drafting); ribbon toggles lit when on; View ▸ ViewCube and UCS Icon get On and Off items (the "On" item toggled the cube off) |
| next | Kernel moved to `5dc40ae` (25 December 2026): compared with `ffcd96e` over 586 made solids, 400 booleans on a grid, 120 pairs and 60 threes of solids that touch, 160 bodies of two solids combined with a third, 59 drawings (266 solids), 159 STEP and 14,005 NC1 files (`crates/solid/examples/kernel_compare.rs`, `docs/solids.md` "Moving to another version of the kernel"). STEP and ACIS solids the kernel's healer changes are taken as it heals them (`body::from_record`: 124 → 159 STEP files open). FILLETEDGE, CHAMFEREDGE, Shell and PRESSPULL work on one solid of a body at a time (`body::solid_by_solid`): on solids that only touch, the kernel (either version) could lose one without a word. What UNION, SUBTRACT and INTERSECT make of such a body is measured against its solids one by one (`body::boolean`). Faces our tracer can't trim go to the kernel's (`KernelTrims`). A rim is taken where its seam ends |
| next | solidcore body files: SMBIN and SMBOUT, and OPEN, IMPORT, EXPORT and Save As of `.smb`, exact, one body a file, in millimetres (`crates/io/src/smb_file.rs`) |
| 3.5.0 | Units: solids inserted, attached, pasted or imported (DWG, DXF, STEP, ACIS, NC1) from a drawing or file of another unit keep their true size; one table of all 24 insertion units (`dimunits::insunits_mm`); kernel accuracy measured in seven units (`crates/solid/tests/units.rs`): exact from microns to metres, kilometre drawings refused by the fixed tolerance |
| next | NC1 parts as blocks (`doc::parts`): a rolled profile keeps its solid inside a millimetre block and its reference scales it, so it keeps its size in any drawing; EXPLODE keeps a reference's Z scale and height; plates open flat instead of as solids |
| next | ACIS files: ACISIN and ACISOUT, and OPEN, IMPORT and EXPORT of `.sat` and `.sab`, through the ACIS translator (several bodies a file, the header's unit) |
| 3.3.0 | SWEEP along a path with sharp corners (`sweep3::mitered`): the path is cut at each corner and the pieces joined, each cut on the corner's miter plane; a straight run is an extrusion past its corners (a disc makes a cylinder, the miter an ellipse), a curved run is swept corner to corner (whole circles of the profile halved, so its faces have no seam) with a straight lead past each corner; turns over 175° refused. Every piece reads back from SAT and SAB. Was: solidcore status 1001 at every corner |
| 3.3.0 | ACIS spheres with several holes: the writer chains a face's loops end to start once its seams are out, whatever their order (a seam running between two holes was kept); the reader checks every solid with a sphere encloses a volume and tries the sphere's poles and seam elsewhere where it doesn't (`turned_sphere`): a ball cut by two planes at an angle was read inside out or not at all |
| 3.3.0 | B-spline edges that are lines, circles or ellipses written as ACIS's exact curves (`acis/exact.rs`): AutoCAD 2027 refused, with 75004 or 75005, every solid with such an `intcurve` (a tapered extrusion's or an extruded arc's rational circles, a partial revolve, a fillet corner's conic, a loft section's straight sides raised to degree 2, the cubic a plane cuts from a cylinder 4e-6 off it); now written as the ellipse- or straight-curve they are, within a millionth of their size, the pcurves on spline faces refitted on the new parameter. DWG 2007 data pages hold their section's whole page size, 0xF800, but the last (`compose/r2007`: AutoCAD finds an object's page from its offset over that size, and with pages of 0xF480 it looked for about one object in fifty after the first page in the wrong one: "errors while opening", and a 3D drawing lost every solid on recovery). DXF 2000 leaves out header variables newer than 2000 in groups 290 and 440 (`$INTERSECTIONDISPLAY` stopped AutoCAD reading the file). Transforms refuse to take a solid past 1e7 units or under 1e-6 (`Solid3d::within_limits`): 3DSCALE by 1e-9 made a solid the file could only keep as its mesh |
| next | Outside fixes for AutoCAD drawings with solids (patches by CyberHegemon on Discord): ACIS reading: an edge starting on a seam traced from the other end of u or v; a transform's shift without the header's scale (inch drawings 25.4 times too far out); a slit loop along a line of contact left out; a pcurve longer than its edge (split circle) taken along the edge; a refused moved solid read again in its own coordinates (far from the origin). DWG: least section budget 256 MB (a data store section kept at its old size); an LZ77 stream opening with its literal count in one byte. 3D view: blocks and dimensions on a tilted plane stood up on it; shaded faces drawn into a picture that keeps the nearest face per pixel (`faces_picture`, on the CPU; X-Ray still back to front), at most one pixel per point and 2 million pixels while the view moves, in buffers kept for the next frame, then at the screen's pixels (at most 4 million) once it has been still 0.2 s, and none without faces (timings under G5); hidden objects and layers off or frozen left out, solids in blocks in the plan view's colour (`render::Within`); ZOOM In, Out, a factor and All change the 3D view, Extents frames tilted blocks and dimensions where they stand; Shift + middle button orbits from the plan view |
| next | Closed splines and whole ellipses as profiles (#238): EXTRUDE, REVOLVE, SWEEP, LOFT and PRESSPULL take them as cubic Béziers and conic arcs, exact up to degree 3 and for conics (`geom::CurvePiece`, `Seg::Curve`); a spline that crosses itself is refused, as the kernel took its lobes for one area. Not checked in AutoCAD yet |
| next | Splines have a height (`Spline::elevation`): 3DMOVE and the gizmo move them along Z, the 3D view lifts them, DWG and DXF keep it (#237). Splines that are not level are still flattened |
| next | ViewCube: an edge or corner lights up on every face it lies on, and takes the pointer a little outside the cube (#217) |
| next | 3D interface plan, step 10: orbit about the model's middle, not the drawing origin (E5 in part; the typed 3DORBIT angles and an orbit about the selection are still to do) |
| next | 3D interface plan, step 9: a Pan hand on the 3D navigation bar |
| next | 3D interface plan, step 8: LIST and properties describe a solid (D3, D5 in part; the palette's editable primitive sizes need A8) |
| next | 3D interface plan, step 7: the right button works in the 3D view (Enter in a command, shortcut menu otherwise) |
| next | 3D interface plan, step 6: a click on a face gives the point on the face (E4 in part; DUCS and the UCS command are still to do) |
| next | 3D interface plan, step 5: window and crossing selection in the 3D view (E7 in part) |

## Left to build

In order of priority. Letters refer to Appendix B.

**1. File compatibility (the owner's first requirement)**
- **A1: LOFT and SWEEP solids with NURBS faces don't open in AutoCAD** (error 75004). Diagnosis in
  Appendix B, A1. *Fix 1 done (step 28): pcurves on the edge's parameter with their real fit
  tolerance. Fix 2 done (step 33): no C0 knots inside spline faces.* Still to do: write the seam as an intcurve parcur and closed-edge
  pcurves as periodic, check the SAB tail. Needs an AutoCAD check.
- **STEP:** all 159 test files open with every solid in them since the kernel moved to `5dc40ae`. More files are needed to
  find what is still refused.
- **Our own tracer** (`traced` in `crates/solid/src/acis/read.rs`) may give way to the kernel's (`pcurve::KernelTrims`),
  which now takes the faces ours can't. By itself it reads the 159 STEP files with the same solids and volumes, a little
  faster. Before ours goes, compare what each writes to ACIS: AutoCAD is strict about pcurves (A1).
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
- Done in the 3D interface plan (steps 1 to 19): UCS command with a tilted UCS, drawing on it (LINE, CIRCLE, ARC, ELLIPSE, POINT, RECTANG, POLYGON), Dynamic UCS, the UCS axes icon and PLAN of the UCS, points on faces, the rubber band and preview, pointing at a solid's height, lighting up the edge or face a prompt picks, window and crossing selection, free orbit.
- Still to do in the 3D view: the modify commands that cut or reshape (OFFSET, TRIM, EXTEND, FILLET, STRETCH) on a tilted UCS (MOVE, COPY, ROTATE, SCALE, MIRROR and PLINE work there); **a GPU path** (G5).
- Sub-object selection (Ctrl+click), grips and Properties for solids, LIST in 3D. The move, rotate and scale gizmos are there (step 34); still to do with them: relocating the gizmo, its own right-click menu (constraints), typed distances and angles while dragging, sub-object gizmos (D4).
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
- Draft PR into `main`; the owner merges. The PR includes this file, updated.
- More detail on building, adding a command and checking in AutoCAD: Appendix A.

---

## Appendix A: how to work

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
5. Labels in every required language (`AGENTS.md`); menu entries in `zh.tsv` are checked by a test.
6. `docs/solids.md` updated, a CHANGELOG line under `## Unreleased` (solids ship in the desktop builds since
   3.0.0), translations of every new string in the required languages (`AGENTS.md`), and this file.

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

## Appendix B: everything still missing compared with AutoCAD

Carried over from `handoff.md` section 3 (last checked against the code on 3 Dec 2026). Items marked
*Done* keep their notes on what is still open around them. Since then: SWEEP, LOFT, PRESSPULL, 3D object
snaps (E3), the 3D transform commands and solids in release builds (I2) were finished; see "Finished" above.

Each item says what AutoCAD does, what DraftCraft has, what to build and what kernel support exists
(solidcore-ops at `5dc40ae` has, among others: `extrude`, `revolve`, `sweep_placed`, `sweep_controlled`,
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
   *Done 2026-12-06 (`crates/solid/src/acis/pcurve.rs`):* where the straight scale strays from the
   edge, the pcurve is fitted again as a cubic B-spline in the edge's parameter (simple knots, as many
   spans as it takes, up to 64), and the deviation it keeps is written as its fit tolerance. On
   AutoCAD's loft, written again, the circle edges' pcurves went from 0.481 off to 0.00067, and the
   sweep's from 0.080 to 0.0006: exactly as near as the surface itself comes to those edges, which is
   finding 2. Tests: `a_pcurve_is_put_on_its_circle_edges_angle`,
   `free_form_solids_written_again_keep_their_pcurves_on_the_edges`. Not yet checked in AutoCAD.
2. **Our surfaces are not AutoCAD's.** Read from the 2018 DWG (procedural loft/sweep caches), they come
   back as cubic patches with interior knots of multiplicity 3 (C0 in parameter, listed in the C0
   discontinuity list). They are up to 4e-4 off the original circle. AutoCAD's own 2000 loft has simple
   knots (C2). ShapeManager may reject C0 knots inside a face: if (1) alone doesn't fix the loft, remove
   the knots (they are geometrically smooth) before writing.
   *Done 2026-12-06 (`crates/solid/src/acis/knots.rs`, The NURBS Book A5.8):* before a non-rational
   spline face is written, each interior knot loses every repeat that leaves the surface within 1e-9 of
   its size. AutoCAD's loft (4 faces, six triple knots each) and sweep (one) come out with double knots:
   C1, listed in the C1 discontinuity list instead of C0; one more removal moves them, so they are C1
   and not C2, and stay so. The parameters do not change, so the pcurves stay on their edges. Tests:
   `knots_put_into_a_smooth_surface_come_out_again`, `a_crease_keeps_its_knots`,
   `free_form_surfaces_are_written_without_their_c0_knots`. Not yet checked in AutoCAD.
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

**A2. DWG 2004–2010 solids stored as SAB.** *Done 2026-12-03:* the binary stream follows the entity's format number 2 directly, up to the end marker (`binary_modeler` in `crates/io/src/dwg/entities.rs`); it is kept in the entity's groups (70 = 2, 310 chunks) and adopted as a solid like a data store record (`binary_groups` in `solid_acis.rs`); saving writes a new SAT description (a SAB can't go in a DXF or pre-2013 DWG entity), and a solid whose data can't be read is left out of a saved file with a read note. Test `autocads_binary_solids_of_dwg_2004_to_2010_open_as_solids` (MASSPROP of `sab-2004/2007/2010.dwg` to four decimals). Without the `solids` feature these entities are still left out and counted, as before.

**A3. A 3DSOLID or BODY with several separate lumps.** *Reading done (section 1).* Still open: SOLIDEDIT
Body ▸ seParate (`body::solid_by_solid` already takes one solid out of a body), a test against AutoCAD's `acad-solids/lumps-*`, and a check in AutoCAD of a DraftCraft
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
- The **gizmos**: *done (step 34)*: move (axis, plane, view plane), rotate (rings) and uniform scale,
  drawn in code, on objects selected in a 3D view (DEFAULTGIZMO), by drag or click-move-click. Still
  open: gizmo relocation, the gizmo's own right-click menu (Set Constraint, Align Gizmo With), typed
  values while dragging, non-uniform scale (meshes), and the gizmo with a command running (3DMOVE's
  own prompts show none yet).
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

- **E1. The UCS command exists for flat UCSs, and X, Y, ZAxis and Face tilt it (step 11); points are still read in the World UCS while it is tilted.** AutoCAD's UCS:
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
- **E6. Several viewports in 3D:** a 3D view, visual style and UCS per tiled model viewport (done:
  steps 27 and 31, each tile's 3D view kept and saved in the VPORT table; a UCS per tile is still to do),
  and per layout viewport (VPOINT/visual style inside a paper-space viewport, plotting it).
- **E7. Selection in the 3D view:** window and crossing selection (rectangle and lasso) in 3D, cycling
  through overlapping objects, selection of 2D objects at their real Z.
- **E8. Commands in non-plan views:** every 2D command (LINE, CIRCLE, MOVE, COPY, ROTATE, TRIM…) used
  while the 3D view is on works in the current UCS with picks in 3D, as in AutoCAD (done for the draw
  commands, MOVE/COPY/ROTATE/SCALE/MIRROR and PLINE in step 26, and OFFSET/TRIM/EXTEND/FILLET/CHAMFER/
  STRETCH/BREAK/LENGTHEN/JOIN in step 32, which still show no preview between steps on a tilted UCS).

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
  *Measured 2026-12-06* (`paint_10k_faces`, an ignored test in `crates/ui-egui/src/canvas/view3d.rs`;
  41 × 41 boxes, 10,086 faces, 20,172 triangles, 1600 × 900, release build, Linux container CPU): the
  scene builds in 36 ms (once per edit); a frame paints in 1.0 ms in Wireframe, 3.9 ms in Realistic,
  25 ms in Hidden and 26 ms in Conceptual. The faces are cheap; the edges are not: Hidden and
  Conceptual cut every edge against the faces in front of it on the CPU (`Occluders`), about 40 frames
  a second while orbiting, short of 60, and egui's own tessellation of the ~12,000 edge shapes comes on
  top (not measured here), as does wasm's slower CPU in the browser. A still view repaints nothing
  (the paint cache). So the first GPU step is a depth buffer for the edges (draw the faces into depth,
  test the edges against it): it removes the cost that misses the target; shading the faces on the GPU
  matters less.
  *Measured 2026-12-22*, after the faces moved into a CPU picture that keeps the nearest face per pixel
  (`paint_10k_faces`; ui-egui at opt-level 3 in a dev build, the other crates at 1 and 2, Windows, 4
  cores shared with other builds, so rough): Realistic now paints a frame in 18 ms, Hidden in 45-63 ms and
  Conceptual in 45 ms, the picture taking about 15 ms of each. The picture alone, 1600 × 900 points,
  best of 5: for the boxes, 16 ms at one pixel per point and 48 ms at two (3200 × 1800) with fresh
  buffers each frame as first written; 15 ms at one, and while the view moves also at two (1600 × 900,
  the buffers kept), and 30 ms for a still view at two (2666 × 1500, the 4 million cap). For 400
  spheres (300,000 triangles, `MAX_TRIANGLES`) it is the triangles that cost: 45 ms at one pixel per
  point, 70 ms at two before and 43 ms moving after. The texture sent to the graphics card while
  orbiting at two pixels per point went from 23 MB a frame to 5.8 MB. Before the picture, Realistic
  painted in 3.9 ms (on the machine above): filling the faces on the GPU into a depth buffer takes
  that cost off the CPU again.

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

## Appendix C: 3D records in DWG (from `DWG-support-3d.md`)

### Where things stood (18 Nov 2026)

`draftcraft-cli roundtrip` in strict mode (`DRAFTCRAFT_CORPUS_STRICT=1`) on AutoCAD 2027's test
drawings (`crates/io/tests/data/acad-solids/`) reported 29 findings, all "lost on save, not written",
all for DXF → DWG. MATERIAL (3 per file, in every file) was one of them. It is fixed on `main`
([DraftCraft-DEV/DraftCraft#29](https://github.com/DraftCraft-DEV/DraftCraft/pull/29), a draft until the owner merges it). That leaves 22 findings, in these types:

| Types | Where | Per file |
|---|---|---|
| `ACDBPERSSUBENTMANAGER`, `ACDBASSOCPERSSUBENTMANAGER` | every drawing with a solid, 2000 and 2018 DXF | 1 each |
| `ACSH_HISTORY_CLASS` and the nodes `ACSH_BOX_CLASS`, `ACSH_CYLINDER_CLASS`, `ACSH_CONE_CLASS`, `ACSH_SPHERE_CLASS`, `ACSH_TORUS_CLASS`, `ACSH_WEDGE_CLASS`, `ACSH_BOOLEAN_CLASS`, `ACSH_LOFT_CLASS`, `ACSH_SWEEP_CLASS` | 2010 and 2018 DXF; AutoCAD's DXF 2000 declares their classes but leaves the objects out, while its DWG 2000 keeps them | 1 history per solid, 1 node per primitive or operation |
| `MESH` | `mesh` | 2 |
| `SURFACE` (2000), `NURBSURFACE` (2018), `PLANESURFACE`, `EXTRUDEDSURFACE`, `LOFTEDSURFACE`, `REVOLVEDSURFACE`, `SWEPTSURFACE` | `surfaces` | 1 each |
| `ACDBASSOCNETWORK`, `ACDBASSOCACTION`, `ACDBASSOCDEPENDENCY`, `ACDBASSOCEDGEACTIONPARAM`, `ACDBASSOCPATHACTIONPARAM`, `ACDBASSOC*SURFACEACTIONBODY` | `surfaces` | 2, 4, 10, 6, 8, 1 of each body |

Things to know before starting:

- **None of these crash anything.** The writer counts each record it can't encode, leaves it out and
  writes a valid file. `left_out` and `empty_extension_dictionaries` in `crates/io/src/dwg/write/mod.rs`
  prune them first, and `cx.known` sets any reference to them to 0 (a 3DSOLID's history, group 350, for
  example). Every saved file reopened in the strict run.
- **DWG → DWG loses them too, on open rather than on save.** The DWG reader can't decode them, so
  opening AutoCAD's DWG reports "N of M object records couldn't be read and were left out". For
  example, `sab-2018.dwg` drops `ACSH_HISTORY_CLASS × 3`, `ACDBASSOCPERSSUBENTMANAGER`,
  `ACDBPERSSUBENTMANAGER`, `ACSH_BOX_CLASS`, `ACSH_CYLINDER_CLASS` and `ACSH_SPHERE_CLASS`, and
  `mesh-2018.dwg` drops `MESH × 2`. The roundtrip's DWG → DWG route shows no "lost on save" only because
  these records never reach the writer. So each type needs both a decoder (DWG → groups) and an encoder
  (groups → DWG).
- **On `main` the 3DSOLIDs of `sab-2004.dwg`, `sab-2007.dwg` and `sab-2010.dwg` aren't read** either
  (`3DSOLID × 3` in the same note). Check whether this branch already reads them.

### Reproduce

```bash
DRAFTCRAFT_CORPUS_STRICT=1 cargo run -p draftcraft-cli -- roundtrip crates/io/tests/data/acad-solids --out <report dir>
```

Read `<report dir>/report.md`: the per-file notes on opening show what the reader left out, and each
route shows what was lost, added or changed.

### The method that worked for MATERIAL

Each drawing's DWG and DXF were saved from the same AutoCAD session, so they keep the same handles: the
DXF tells you what each DWG field means. Only AutoCAD's files, the public DXF Reference and the ODA's
public DWG specification were used (clean-room, AGENTS.md).

1. **Dump the record's bits.** Add a temporary `eprintln!` where the codec starts the type's own fields.
   For style objects that's `crates/dwg/src/read/styles.rs` (`decode`); for other objects,
   `crates/dwg/src/read/nongraphic.rs`; for entities, `crates/dwg/src/read/entities.rs`. Print the data
   stream from there to its end (`s.dat.clone()`, `s.dat.end()`), then run
   `draftcraft-cli info file.dwg`. Revert the print afterwards.
2. **Account for every bit.** Write a scratch parser (outside the repo) using the bit codes (B, BS, BL,
   BD, RC, TV, …) and work out the layout until every record of the type, in every version you have
   (2000, 2004, 2007, 2010, 2013, 2018), parses with no bits left over. Strings sit in the text stream
   from 2007 on and inline before that, so the 2000 and 2004 files show where the strings go.
3. **Know AutoCAD 2027's DXF rule.** It writes a group only when its value differs from AutoCAD's
   default. In MATERIAL, a map's source was 1 (an image file, the default, so no group 72), a matrix was
   the identity (no group 43 at all), and the channels were 127 (no group 94). The older AutoCAD that
   saved `mi201` wrote source 0, so its DXF has `72 0`; the codec only knew that form. When encoding,
   supply the default for any group the DXF leaves out. When decoding, leave the defaults out, so the
   output matches AutoCAD's DXF.
4. **Encode only what you understand.** Write fixed defaults for the fields you don't model, and return
   `Err` for any group or value you can't place: the record is then left out and counted, never guessed.
   No panics: `get()`, checked conversions, capped counts.
5. **Test it three ways, as `main`'s MATERIAL fix does.**
   - A codec unit test with AutoCAD's exact bits as the expected output (`styles.rs`, `BYLAYER_2018`).
   - AutoCAD's DWG reads to the groups its DXF of the same version gives.
   - AutoCAD's DXF saved as a DWG of every version reads back the same.

   Check that the new tests fail without the fix (`crates/io/tests/it/style_objects_dwg.rs`).

### Suggested order

1. **`ACDBPERSSUBENTMANAGER` and `ACDBASSOCPERSSUBENTMANAGER`.** One of each in every drawing with a
   solid, and small (in `sab-2018.dxf`: groups 90 only, plus a 290). Both are owned by the named-object
   dictionary (330 = C). This is the most value for the least work: with them, 9 of the 22 findings (every
   2000 DXF but `surfaces`) go away.
2. **Solid history: `ACSH_HISTORY_CLASS` and the `ACSH_*_CLASS` nodes.** A history (`AcDbShHistory`:
   90, 91, 360 → its `ACAD_EVALUATION_GRAPH`, 92, 280, 281) belongs to a 3DSOLID. Each node
   (`AcDbEvalExpr`, `AcDbShHistoryNode` with a 4×3 transform in 40–55, colour 62, material 347;
   `AcDbShPrimitive`, then the primitive's own subclass, such as `AcDbShBox` 40/41/42 = length, width,
   height) belongs to the graph. When they're left out, the solid keeps its shape but AutoCAD loses
   its history and primitive grips. Write the graph and its nodes together. Check in AutoCAD that the
   file opens without recovery, because a graph whose nodes are missing may not.
3. **`MESH`** (`AcDbSubDMesh`). The DXF gives it whole: vertices, faces, edges, creases. It's an entity
   with no ACIS data, so it's the most self-contained of the entities. Add it to
   `crates/io/src/dwg/write/entities.rs` and to the reader.
4. **The surfaces.** They're modeler entities like 3DSOLID: reuse `solid::modeler`
   (`crates/io/src/dwg/write/solid.rs`) for the ACIS part (SAT text up to 2010, the data store from
   2013), then add `AcDbSurface` (its isolines) and each type's own subclass (the extrusion, sweep,
   revolution or loft parameters and transforms; the NURBS surface's data). `surfaces-2000.dxf` stores
   the NURBS surface as a plain `SURFACE`, `surfaces-2018.dxf` as `NURBSURFACE`. `procsurf` has the
   procedural surfaces' history (`ACSH_SWEEP_CLASS`).
5. **The associative network (`ACDBASSOC*`).** The largest piece, found only in `surfaces`. Without it
   the surfaces stay but lose their associativity, so do it last.

### Related gaps on `main` (not 3D, found along the way)

- **The DWG reader drops the extended data of the objects it keeps.** `object_tags` in
  `crates/io/src/dwg/carry.rs` builds an object's DXF groups without its extended data. For example,
  the Global material's `ACAD` data (`1070 -1, 3, 0, 1000 "", 1071 0, 1070 0`) is in AutoCAD's DWG,
  and in DraftCraft's DWG of the same drawing, but not in the drawing either one opens to.
- **Materials get new handles on DXF → DXF and DXF → DWG** (in the baseline too), so the header's
  `$CMATERIAL` points at nothing and is lost.

## Appendix D: STEP, what's still open (from `STEP-SUPPORT.md`)

Phases 1–4 are done (OPEN, IMPORT, EXPORT with assemblies, units and colours; `docs/solids.md`, "STEP
files"). Still open: product names on solids (needs DraftCraft's own registered application, or blocks
that can tilt); per-face colours (A9); AP242 tessellated models (A11); STL; IGES; STEP in the browser (I1);
phase 5's AutoCAD checks of STEP → DWG for spline-faced parts (depends on A1). Assemblies come in as placed
solids sharing one stored body, not block references, until block references can tilt out of the XY plane.
