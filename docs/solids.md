# 3D solids with solidcore

This page has two parts:
- **Status**: what the 3D branch built (`feat/solids-3d`, now merged into `3D`), how to try it, measurements, decisions and open questions. It is kept current.
- **The advisory** that planned the work (written 2026-11-09), unchanged except for its status line. It planned the work on SolidCraft's kernel; the kernel is now solidcore (see Decisions), and the plan's stages, file form and ACIS work stand as written.

## Status

Updated 2026-11-15. Stages S0, S2, S3 and S6 are done, and S4 is done in part. S5 and S7 (the ACIS writer and reader) are done for solids bounded by planes, cylinders, cones, spheres and tori; free-form (NURBS) faces are read and written, not yet checked in AutoCAD (see The ACIS translator). S1 was not needed. Everything is behind the cargo feature `solids`. Without the feature, the build, the tests and the wasm check are exactly what they were.

The kernel is [solidcore](https://github.com/tangency-labs/solidcore) (Apache-2.0): a pure-Rust B-rep modeller, a port of NVIDIA's SMLib, with no `unsafe`, building for wasm32. It replaced SolidCraft's truck-based kernel on 2026-11-14, at the owner's request.

### Trying it

```bash
cargo run --release -p draftcraft --features solids -- --sample
```

The feature chain:
- `draftcraft-engine/solids` turns on `draftcraft-solid/kernel`.
- `draftcraft-io/solids` opens AutoCAD's 3DSOLIDs as solids, saves solids as 3DSOLIDs, and reopens the interim form. `draftcraft-engine/solids` turns it on.
- `draftcraft-ui-egui/solids` adds the 3D view and the ribbon tab.
- `draftcraft-mcp/solids`.
- The apps `draftcraft`, `draftcraft-cli` and `draftcraft-web` each have a `solids` feature that turns on the ones they use.

`cargo xtask ci --solids` runs the clippy and test steps with the feature on (see Measurements for the cost).

### Where it sits

| Crate | Layer | What it has |
|---|---|---|
| `draftcraft-solid` (new) | L0 | The only crate that names the kernel (`cargo xtask layers` enforces it). It holds the body type, primitives, extrude and revolve, booleans, slice, fillet, chamfer, shell, mass properties, the display look, exact hidden-line projection and sections. It converts between `draftcraft-geom` and the kernel's vectors here and nowhere else. It uses `solidcore-ops` (the modelling API), `solidcore-record` (profiles, planes, the portable B-rep record) and `solidcore-tess` (display meshes). Without its `kernel` feature it is empty. |
| `draftcraft-doc` | L1 | `EntityKind::Solid3d`, which holds: the exact body in solidcore's binary `.smb` format behind DraftCraft's 8-byte header `DCSMB001`; a placement matrix; the look (edges and a triangle mesh in the body's own coordinates); and the face count, edge count and volume. The document never calls the kernel. MOVE, ROTATE, SCALE and MIRROR change only the placement. 2D drawing, snapping and selection read the edges projected to XY. |
| `draftcraft-io` | L3 | The DXF and DWG form (below). |
| `draftcraft-engine` | L4 | The commands (`cmd/solids/*`) and the 3D view state (`view3d.rs`). |
| `draftcraft-ui-egui` | L5 | The *3D Modeling* ribbon tab, its icons (drawn in `icons.rs`), and the 3D drawing area (`canvas/view3d.rs`). |

Bodies are kept near their own origin. A solid is made around its base point and placed by its matrix. Booleans and other edits work in a frame at the first solid's origin. This keeps kernel tolerances relative to the part even at survey coordinates.

### Commands

| Command | Notes |
|---|---|
| BOX, WEDGE, CYLINDER, CONE, SPHERE, TORUS | JSON and interactive prompts. |
| EXTRUDE, REVOLVE | Profiles can be circles, closed polylines (with bulges) or regions. The profiles are erased unless `keepProfiles` is set. EXTRUDE takes a taper angle. |
| UNION, SUBTRACT, INTERSECT | These are the existing region commands. When solids are selected, they use the kernel. |
| SWEEP | Carries closed profiles (circles, ellipses, closed polylines with bulges, closed splines, regions; holes swept and cut) along a path: a line, an arc, a circle, a polyline, a 3D polyline, a clamped spline or a helix. Alignment (default on) turns the profile square to the path's start; the base point defaults to the profile's centre. The path runs from the end nearer the profile. Scale and Twist say "not available yet". |
| LOFT | Through two or more closed cross sections in the order picked, smooth (degree up to 3) or Ruled (Settings), or one section to a point (POint). Sections with holes are refused. Guides and Path say "not available yet". |
| PRESSPULL | Click a solid's face and give a distance: the face moves along its normal (`ops::offset_faces`). Click inside a closed object (the smallest one around the click, in any plane): it is extruded along its normal; drawn on a solid's face, pulling out adds to that solid and pushing in cuts it, elsewhere it makes a new solid. It repeats until Enter, as AutoCAD's does. |
| SLICE | Cuts by a plane given as origin and normal, two points, or XY/YZ/ZX. Keeps both sides or the side with a given point. A point typed as `x,y,z` (or `@dx,dy,dz`) keeps its Z: the XY plane goes at that height, and the side point can be above or below it; a picked point is in the XY plane. A side point on the plane is refused. |
| FILLETEDGE, CHAMFEREDGE | Edges are picked by a point near them, along the current view: in plan the top edge of a box, seen from below the bottom one. |
| SOLIDEDIT | Only the Shell operation; it can remove faces, picked as the face nearest the viewer along the current view. Other operations report "not available yet". |
| INTERFERE | Reports whether solids interfere. It can create the interference solid. Solids whose boxes are apart are ruled out without the kernel; each body is read once; the interference is drawn only when it is created. |
| MASSPROP | For solids: mass at density 1, volume, surface area, bounding box, centroid, moments and products of inertia about the origin, radii of gyration, and moments about the centroid. |
| FLATSHOT | Hidden-line view as lines, arcs and circles (exact where the projection is a line or an arc). Hidden lines can be shown in the HIDDEN linetype. |
| SECTION | The cut through solids as regions. |
| VPOINT, 3DORBIT, PLAN, VSCURRENT | The 3D view (S4, below). Without the feature, 3DORBIT still says "not available yet". |
| 3DMOVE, 3DROTATE, ROTATE3D, 3DSCALE, MIRROR3D, 3DALIGN, 3DARRAY | Not behind the feature (`crates/engine/src/cmd/modify3d.rs`). They work on every object through `EntityKind::transform3` (`crates/doc/src/entity/transform3.rs`). A transform that keeps XY level is a plan transform plus mapped heights, for every kind. One that tilts XY moves lines, points, 3D polylines, faces, meshes, circles, arcs, ellipses and polylines into their new plane (extrusion direction and angles) and solids by their placement. The kinds that can't leave the XY plane yet are left as they were, and the command says how many. A typed `x,y,z` keeps its Z; a picked point is at ELEVATION. |

**Solids of several pieces.** UNION of solids that touch only at a point or along a line, or not at all, gives one body of several solids, as in AutoCAD. The kernel's rounds, bevels, shells and face moves can lose one of them or turn it inside out and report nothing (both versions we have used; two boxes corner to corner, 128 in all, came out as 0.05). So FILLETEDGE, CHAMFEREDGE, SOLIDEDIT Shell and PRESSPULL take the solid that was picked out of the body, without the marks its neighbours left on it, change it and join it to the others again (`body::solid_by_solid`). Along a line where two solids each have an edge, both edges are meant; at a corner where they touch, one edge of one of them. The line along which one solid lies on a face of another is no edge of that face, and picked as one it is refused. Sections, moving, measuring, STEP and ACIS work on the whole body.

**Booleans** (UNION, SUBTRACT, INTERSECT, SLICE, PRESSPULL; `body::boolean`). The kernel tests the topology of what it makes, not its volume, and says so. Of two solids that is enough. Of a body of solids that touch it is not: in random cuts this version turned what was left of one of them inside out, and the version before cut with one of two only. So what the kernel makes of such a body must have the volume worked out solid by solid, from what each two of them have in common (`shared`). Where it has not, or the kernel refuses, the result is put together of what it makes of the solids one by one, and measured again. Solids whose boxes are apart it gets right, so there nothing is measured: on a body of a hundred pieces that would take as long as the cut. What the kernel refuses of two bodies is tried once more the other way round (`at_once`): the two exchanged, or for a cut, what lies in the space around the cutter. Many solids are joined at once (`body::union`: UNION, and the pieces of an ACIS body). One after another, each is intersected with all before it, and the time grows with the square of their number; that is only done where joining them at once fails. Where some of them touch, each is looked for in the result at points just under its faces, and the result may hold no more than they do together. A result that no record can be made of can't be drawn either, and is refused (`whole`): one with an edge of no length, or with a solid whose faces are there while its inside is taken for empty space (once in 180 random pairs and threes of solids that touch).

A command that works through several objects (EXTRUDE of several profiles, SLICE of several solids, FLATSHOT, UNION/SUBTRACT/INTERSECT of solids and regions) changes all of them or, when it fails, none (`Session::all_or_nothing`).

All of them are `CommandSpec`s with tests (`crates/engine/src/cmd/solids/tests.rs`). They are reachable from the command line, scripts, the CLI, the control channel and MCP. 3D object snaps (3DOSNAP, F4 and the status bar's 3D Object Snap button; 3DOSMODE, default 11 = off with Vertex and Center of face chosen) work in the 3D view at any point prompt: Vertex, Midpoint on edge and Center of face (flat faces) on solids, the corners and middles of 3D polylines and other objects in space, and Nearest to face. A snap hidden behind a face is not taken. Clicking a snapped point enters it with its height (`Session::point_z`), so a command gets a point in space. Knot and Perpendicular can be chosen but find nothing yet (`crates/ui-egui/src/canvas/snap3d.rs`).

They sit on the ribbon's *3D Modeling* tab, which has four panels: Modeling, Solid Editing, Section and View. Their labels are translated into Italian and Chinese.

### The ACIS translator (S5 and S7)

AutoCAD keeps a 3D solid as a 3DSOLID entity whose shape is ACIS data: SAT text in the entity's groups 1 and 3 (scrambled: each printable character `c` stored as `159 - c`) up to AutoCAD 2010, and SAB in the file's data store (ACDSDATA, one `ASM_Data` record per entity, keyed by its handle) from AutoCAD 2013. DraftCraft reads and writes both.

- **Where:** `crates/solid/src/acis/` (`read`, `write_sat`, `write_sab`, `scramble`) does the ACIS work; `crates/io/src/solid_acis.rs` does the files (`adopt` on open, `for_saving` before the DXF and DWG writers).
- **How:** both directions go through STEP, which describes a B-rep the way ACIS does and which solidcore reads and writes (`solidcore-step`).
  - Reading, `cadmpeg-asm` (Apache-2.0, 0.6.12) frames and decodes the ACIS records, in any dialect AutoCAD writes (ACIS 400/700, ShapeManager 21500 and later; text or binary), into a neutral B-rep. `acis/read.rs` writes it as STEP topology, applies the body's transform, bounds whole spheres and tori with seams, and solidcore's STEP reader makes the body (pcurves, tolerances).
  - Writing, solidcore writes the body as STEP and `acis/write.rs` turns the STEP entities into ACIS records: body, lump, shell, face, loop, coedge, edge, vertex, point, `plane-`, `cone-` (cylinders too), `sphere-` and `torus-surface`, `straight-` and `ellipse-curve`; a B-spline face as `spline-surface { exactsur … }` with an `exppc` pcurve on each of its coedges, a B-spline edge as `intcurve-curve { exactcur … }`, laid out as AutoCAD 2000 writes its own LOFT and SWEEP. Faces that go all the way round lose their seams, as ACIS has them, and a cone's apex becomes a loop of one point edge (an edge with no curve that starts and ends at the tip): without it AutoCAD calls the cone an invalid solid with no volume. `acis/model.rs` encodes the records as SAT in save format 400 (the format AutoCAD writes in DWG and DXF 2000 files, which every AutoCAD reads: no history fields after an entity's attribute, no parameters or convexity on an edge, the header counting the records) or as SAB in save format 700. SAT was 700 at first: AutoCAD 2027 took it from DXF but discarded every such solid from a DWG 2000 or 2010 file (`Error Code Number is 75003`, `eCannotRestoreFromAcisFile`). In a DWG 2000 to 2010 file the SAT lines end with a line feed alone, as in AutoCAD's own files, and keep the `End-of-ACIS-data` line (AutoCAD's own SAT has none, its header counting the records; a SAT whose header gives no count needs it).
  - Units: AutoCAD takes ACIS coordinates as drawing units (the header says 1 mm per unit); so does DraftCraft, both ways.
- **Opening:** every 3DSOLID whose data reads becomes a solid (placement identity); its entity groups and its data store record move to `Foreign::acis` (an `AcisSource` by handle, with the solid as read). One that doesn't read is kept exactly as saved and written back, and the drawing's read notes say how many and why.
- **Saving:** a solid becomes a 3DSOLID for the file's version: SAT 400 in groups 1/3 with `70 1` for 2000 to 2010 (plus `AcDb3dSolid` / `350 0` from 2007), and `290 1`, a GUID and a data store record of SAB for 2013 and later. The existing DXF and DWG writers write it like any 3DSOLID read from a file; in DXF it carries `100 AcDbEntity` before its layer, without which AutoCAD refuses the whole file. A solid the writer can't describe (free-form faces) keeps the interim form below, and the save says how many.
- **Saving AutoCAD's own back:** a solid, body or region still as it was read (same body and placement, same region, same handle) is written with AutoCAD's description from `Foreign::acis`, not a new one, when the file holds it as it is: the same form (SAT up to 2010, SAB from 2013) and a version no older than the file it came from (an older AutoCAD discards a newer ACIS). Its ACIS version, history (the `350` handle to the kept history object), face colours and other attributes survive; an edited, copied or down-saved one gets DraftCraft's description. The entity's properties (colour, linetype, lineweight, linetype scale, visibility, transparency) are the drawing's either way (`dxf_write::property_groups`). A solid only moved or turned (no scale, mirror or stretch) keeps the description too: the body's `transform` record is composed with the move, or one is added (`acis::retransform_sat` for SAT with the body shape of ACIS 400, `acis::retransform_sab` for SAB with four-byte references).
- **Checked against AutoCAD:** `crates/io/tests/data/acad-solids/` holds drawings made in AutoCAD 2027 (box, cylinder, cone, sphere, torus, wedge; SUBTRACT, FILLETEDGE, CHAMFEREDGE; LOFT, SWEEP) as DXF 2000/2010/2018 and DWG 2000/2013/2018. The tests (`crates/io/src/solid_acis/tests.rs`) open them and compare each solid's volume and centroid with AutoCAD's MASSPROP (four decimals): all match. Solids saved in every version reopen with the same mass properties, and AutoCAD's solids saved again by DraftCraft stay solids. The other way round was checked on 2026-11-15. AutoCAD 2027 opened DraftCraft's DWG and DXF files in every version (2000, 2010, 2013 and 2018), each holding a box, cylinder, cone, sphere, torus, frustum, box with a hole and turned box, and AutoCAD's own drawing saved again by DraftCraft as DWG 2018 and DXF 2000. The only message was AutoCAD's note on DWG files from other programs. AUDIT found nothing, SOLIDEDIT called every solid a valid ShapeManager solid, and MASSPROP's volume, centroid and bounding box matched to four decimals.
- **NURBS faces written by DraftCraft fail in AutoCAD (checked 2026-11-17):** AutoCAD's LOFT and SWEEP moved in DraftCraft and saved don't load in any version (`Error Code Number is 75004`). The pcurves are not on their edges' parameter, and the sweep's seam and closed edges are not written as AutoCAD writes them. `3D-roadmap.md` (Appendix B, A1) has the diagnosis and the fix. Reading NURBS faces works: solidcore has no exact pcurve of a spline edge on a spline surface, so the reader hands it ACIS's own (`impl Trims for Kernel`), resampled onto the kernel's edge parameter where the two differ. What cadmpeg-asm leaves out is filled in from the records (`acis/read/legacy.rs`): SAT 400's `exppc` pcurves and `parcur` rails, and ASM text's procedural surfaces (`loft_spl_sur`, `sweep_sur`) and helices. SAB keeps save format 700 for NURBS faces too, the subtypes named in full and with the later formats' fields (`Tok::Sab` in `acis/model.rs`).
- **Regions and bodies:** a REGION (a sheet body: flat, double-sided faces, each edge used once) opens as a DraftCraft region when its faces lie on the XY plane and its edges are lines and arcs (`acis::read_region`), and a region is saved as a REGION (`acis::write_region_sat`, `write_region_sab`): one lump per outer loop and its holes, a plane face on z = 0, outer loops counter-clockwise about +Z and holes clockwise. A BODY holding a solid opens as a solid that is saved as a BODY again (`Solid3d::body_entity`). Other REGIONs and BODYs are kept as saved, with a read note. Checked on 2026-11-15: AutoCAD 2027's own regions (`acad-solids/regions-*`, DXF 2000/2010/2018 and DWG 2000/2013/2018: rectangle, circle, plate with a hole, slot with an arc, two squares in one region) open with area, perimeter and centroid equal to AutoCAD's MASSPROP (`autocad_regions_open_as_regions_in_every_format`); DraftCraft's regions saved as DXF and DWG 2000, 2010, 2013 and 2018 open in AutoCAD 2027 as REGIONs with the same MASSPROP, AUDIT finds nothing and EXTRUDE takes them. Region MASSPROP is exact on arcs (each arc's circular segment), equal to AutoCAD's to four decimals, moments included.
- **Several lumps and mirrors:** the lumps of one ACIS body open as one solid of several pieces (`bodies_of` joins them), and a body whose transform mirrors opens mirrored (the kernel body is transformed).
- **Not yet:** Regions off the XY plane or with elliptical or spline edges are kept as saved, and so are regions with a mirrored transform.
- **ACIS files (`.sat`, `.sab`):** the same translator reads and writes standalone ACIS files (`crates/io/src/acis_file.rs`). OPEN, IMPORT and ACISIN read one: every body becomes a solid, scaled from the file's unit (the header's scale, millimetres per unit; SAB's is in its header's first double, since the binary decoder's own factor is not the unit) to millimetres for OPEN, or to the drawing's units for IMPORT and ACISIN (`acis::read_with_units`). EXPORT and ACISOUT write one: SAT text in save format 400 or SAB in save format 700, chosen by the extension, the solids placed and scaled to millimetres, one ACIS body each, one after another in one stream (`acis::write_sat_bodies`, `write_sab_bodies`). ACISOUT writes the selected solids, else every solid in model space. The kernel's own body (`.smb`) stays the drawing's truth; ACIS is a file format in and out, as DWG is for the drawing.
- **solidcore body files (`.smb`):** one body in the kernel's own binary form, the bytes a drawing keeps behind its `DCSMB001` header (`Body::to_smb`, `Body::from_smb`), so nothing is translated (`crates/io/src/smb_file.rs`). The format has no unit, name, colour or signature: DraftCraft writes millimetres and reads them as millimetres, and knows the file by its extension. OPEN, IMPORT and SMBIN read one; IMPORT and SMBIN scale it to the drawing's units. EXPORT and Save As write the drawing's one solid and refuse several. SMBOUT writes the selected solids, else every solid in model space (those inside blocks, such as steel parts, included), a file each (`NAME-1.smb`, `NAME-2.smb`...); it makes every body before writing the first file, and refuses when a numbered file exists (`overwrite`). Tests: `smb_file.rs` and `crates/engine/tests/smb_exchange.rs`.

### STEP files

OPEN, IMPORT and EXPORT read and write STEP (`.step`, `.stp`; ISO 10303-21, the solid models of AP203, AP214
and AP242). What is still open is in `3D-roadmap.md` (Appendix D).

- **Healing:** the kernel joins what a file's numbers leave a little apart as it builds a solid. When that takes an
  edge or a thin face away (a slot side 0.001 wide), it can't say any more which face of the file is which;
  `ops::Body::from_record` refuses such a solid. `body::from_record` takes it if it is closed, since nothing here
  asks for that order. An ACIS solid can be read in several ways (`to_bodies`), and one that needs no healing goes first.
- **Reading** (`draftcraft_solid::step::read_step`): solidcore's Part 21 parser and STEP topology reader make
  each solid, with the file's pcurves where it has them and the kernel's fit where not (the ACIS translator's
  trims, `acis::file_trims`). Where the kernel has no fit (a spline edge on a spline surface), the edge is traced
  on the surface (`traced` in `acis/read.rs`: its points found by Newton steps, more of them where the lifted
  pcurve strays past half the tolerance) and the kernel is asked again; faces it could do itself are untouched. A
  face that can't be trimmed that way either goes to the kernel's own construction (`pcurve::KernelTrims`). The module then walks the product structure: product definitions, their shape
  representations and the representations linked to them, component occurrences with their placements
  (`rep_1` is normally the component; crossed items are recognised by which representation lists them), mapped
  items, units (bodies come in millimetres) and colours (`STYLED_ITEM`, `COLOUR_RGB` and AP214's predefined
  colours). The walk is adapted from SolidCraft's `crates/kernel/src/step_in` (MIT OR Apache-2.0). Caps: 512
  MB of text, 32 levels of assembly, 200,000 placed solids, 1,000,000 component visits; what can't be read
  becomes a read note and the rest of the file still opens.
- **Placing** (`draftcraft_io::step`): every placed copy of a body is a `Solid3d` whose `placement` is the copy's
  full 3D placement; copies of one body share the stored body (`Arc`), so a 200-bolt assembly keeps one bolt.
  Block references can't tilt out of the XY plane yet, so assemblies are not made into blocks. OPEN makes a new
  millimetre drawing; IMPORT brings the solids in at the drawing's units (a uniform 3D scale in each placement,
  as the import's own scale is a plan scale). An IFC file (same Part 21 format) is refused with a reason.
- **Writing** (`draftcraft_solid::step::write_step`, `solidcore_step::write::product`): an AP242 file in
  millimetres whose root product places one part per distinct stored body, so copies are written once; a solid
  whose placement is scaled or mirrored is written as a part of its own, moved into place. Solids in block
  references in model space are written where the references put them; true colours are written as colours.
- **Not yet:** the products' names on the solids (DraftCraft would need its own registered application for
  that data), per-face colours, AP242 tessellated models (meshes), IGES and STL.
- **Tests:** `crates/solid/src/step/tests.rs` (round trips with exact volumes, shared bodies, rotations, units,
  colours, mirrored and scaled placements, hostile and recursive files), `crates/io/src/step.rs` (drawings,
  units both ways, blocks, IFC refused) and `crates/engine/tests/step_exchange.rs` (EXPORT and IMPORT).

### Saving (S3, the interim form)

Solids the ACIS writer can't describe yet, and every solid in a build without the `solids` feature in `draftcraft-io`, are saved in this form. In DXF and DWG, such a solid is written as two things:

1. **A polyface mesh** (POLYLINE) that any program shows. The edges between triangles inside one face are invisible. A mesh past 32767 vertices or faces is split into several meshes.
2. **An extension dictionary on the first mesh**, with the entry `DRAFTCRAFT_SOLID` pointing to an XRECORD. The XRECORD groups are:

   | Group | Holds |
   |---|---|
   | 1 | `DraftCraft solid 2` |
   | 90 | Mesh count |
   | 91, 92 | Face count, edge count |
   | 140 | Volume |
   | 16 × 40 | Placement, row-major |
   | 93 | Body length |
   | 310 | The body, in chunks of 127 bytes |
   | 300 | One per mesh, in order: its fingerprint (vertex count, face count, a hash of the face indices, bounding box) |

On open, `draftcraft-io` with `solids` finds the marked meshes and turns them back into the solid. It drops the extra meshes, the record and the dictionary, and draws the solid from its body.

- **Only unchanged meshes come back:** the first mesh and each other mesh must match their fingerprints. A mesh edited or moved in another program, or a copy (AutoCAD's COPY copies the record with the mesh), stays the mesh it is now. The other meshes are found by fingerprint, never by position: a mesh missing means no solid, and no other mesh is taken or deleted (tested).

- **Without the feature:** the meshes stay meshes and the record is kept as foreign data, so a save writes it back.
- **A damaged record:** the mesh is kept and nothing crashes (tested).
- **The save tells the user:** it says on the command line (and in `solidsAsMeshes`) how many solids other programs see as meshes: those not saved as 3DSOLIDs.
- **Open time:** only the solids that come back from their meshes are drawn from their bodies on open (a look past 200,000 triangles keeps the mesh's). Solids read from ACIS get their look as they are read; nothing is drawn twice.

S1 (native DWG items) was not needed for this. The DWG writer already writes POLYLINE, DICTIONARY and XRECORD with binary 310 groups. The direct DWG reader keeps the extension dictionaries and objects, and DWG 2013/2018 solids from other programs already keep their data-store geometry (`e284f21e`).

### Drawings from solids (S6)

- **FLATSHOT.** solidcore had no hidden-line module when this was built, so `draftcraft-solid` makes the view (`crates/solid/src/views.rs`):
  - Each B-rep edge is projected exactly where it can be: a straight edge always, and a line or arc that lies in a plane parallel to the paper, read exactly by the kernel (`prism::planar_edges`). Other curves (a circle seen at an angle) are drawn as short chords.
  - The silhouettes of curved faces are found on the display mesh: the mesh edges, inside one face, between a triangle facing the viewer and one facing away. They are marked inexact.
  - Each line is sampled finely and every sample tested against the triangles of all the solids' meshes in front of it. Runs of visible and hidden samples become pieces, and an exact edge keeps its exact form cut to each run.
  - A piece lying on top of a nearer line (a back edge behind a front edge) is left out, as a drafter would draw it. Cylinder seams are not drawn.
  - Faces the mesher could not mesh are counted and reported.
- **SECTION** slices the solid and outlines the cut face from its exact edges.
  - The output is regions.
  - A cut parallel to XY stays where it is; other cuts are laid flat at a base point.

### 3D view (S4, in part)

The engine keeps a 3D view per drawing: a direction, a framing and a visual style.
- **VPOINT** takes named views (top … nwiso) or a viewpoint x,y,z.
- **3DORBIT** turns the view by azimuth and elevation. Interactively, you drag with the left button; Shift plus the middle button orbits at any time.
- **PLAN** goes back to the plan view.
- **VSCURRENT** picks the style: 2D Wireframe (the plan view), Wireframe, Hidden, Realistic, Conceptual, Shaded, Shaded with edges, Shades of Gray, X-Ray.

These change the view, never the drawing, and are not undone.

The drawing area paints the 3D view on the CPU with egui's painter:
- **Projection:** orthographic.
- **What it draws:** every object where it is in space (`draftcraft_render::wire3d::placement`). Plan objects at a height are lifted to it. Lines and points with Z, 3D polylines, 3DFACEs, polyface meshes, helices, objects with thickness (extruded, with side faces), circles, arcs, ellipses and polylines in other planes, and block references with Z, rotation or arrays are drawn as 3D wires; 3DFACEs, meshes and thickness sides are filled. The rest lie on the XY plane; solids are drawn from their looks, those inside blocks too (placed by each reference, nested to `MAX_BLOCK_DEPTH`, and selected through the outermost reference). A mirrored solid's triangles are wound back so their outsides stay outside (`Solid3d::world_triangle`); the meshes a file keeps are wound the same way.
- **Faces:** filled back to front.
- **Edges and silhouettes:** cut into short pieces, each tested against the faces in front of it on a screen grid. So the Hidden and shaded styles show only the edges a viewer sees, including the silhouettes of curved faces. Faces off the view are left out of the grid.
- **Repaints:** what was painted is kept until the drawing, the view, the canvas or the selection changes, so a repaint with nothing changed sorts and cuts nothing again.
- **Navigation:** the wheel zooms about the cursor and the middle button pans.
- **Clicks:**
  - At a selection prompt, a click picks the front-most solid, or a 2D object within 5 points.
  - With no command running, a click toggles the selection.
- **Gizmos** (`crates/ui-egui/src/canvas/view3d/gizmo.rs`). With objects selected and no command running, the gizmo DEFAULTGIZMO names (0 move, the default; 1 rotate; 2 scale; 3 none) sits in the middle of their box in space (`Session::middle3d`), lined up with the UCS and 80 points long however the view is zoomed.
  - Move: an arrow per axis (X red, Y green, Z blue) moves along it, a square per plane moves in it, the middle moves in the view plane.
  - Rotate: a ring per axis turns about it through the middle; the angle is read round the ring in its plane, or along the ring when it is seen edge on, in whole degrees and keeping to multiples of 15° within 2.5° of them.
  - Scale: any part scales alike from the middle, by how far the pointer goes from it.
  - Drag a part, or click it, move and click again. While it moves the objects' edges show where they go with the distance, angle or factor beside the pointer; Escape puts it down. Letting go runs `3dmove`, `3drotate` or `3dscale` with the selection's handles, so the change is one undo step, and the objects stay selected.
  - Choose the gizmo with `defaultgizmo.move`, `defaultgizmo.rotate`, `defaultgizmo.scale` and `defaultgizmo.none` (the ribbon's Selection panel, the right-click menu's Gizmo submenu) or by setting DEFAULTGIZMO, which is kept with the user's profile.
  - At a point prompt, a click gives the point on the XY plane under the cursor. A view looking along that plane asks the user to type the point instead. Commands that pick an edge or a face (FILLETEDGE, CHAMFEREDGE, SOLIDEDIT Shell) take the line of sight through that point along the view, so they get what was clicked.

### The 3D Modeling workspace

The interface follows the structure of AutoCAD's 3D Modeling workspace on Windows. Only the structure is taken from it: the names of tabs, panels and commands and where they sit. Every icon is drawn in code (`crates/ui-egui/src/icons.rs`); no artwork, icons or help text come from AutoCAD.

- **Workspaces.** With `solids` on, there are four built-in workspaces, *2D Drafting* (the ribbon), *Classic* (a menu bar and docked toolbars), *3D Modeling* and *Command Line*. You pick one from the workspace switch in the Quick Access Toolbar, from the Workspace Switching button in the status bar, or with WSCURRENT. None of them can be renamed, deleted or overwritten (`crates/ui-egui/src/workspaces.rs`).
- **Ribbon in 3D Modeling** (`SOLID_TABS` in `crates/ui-egui/src/ribbon.rs`). Then come the shared tabs (Insert, Annotate, View, Manage, Output and so on).
  - **Home:** Modeling, Solid Editing, Draw, Modify, Section, View (visual style, preset views, orbit, plan) and Layers.
  - **Solid:** Primitive, Solid, Boolean, Solid Editing, Modify (3D Move, 3D Rotate, 3D Scale, 3D Align, 3D Mirror, 3D Array), Selection (the gizmo, the one in use lit) and Section.
  - **Visualize:** Views (the ten preset views and the plan view) and Visual Styles.
  
  In 2D Drafting the Home tab is the 2D one, and the Solid and Visualize tabs follow it.
- **Preset commands.** The ribbon and the viewport controls run one command per preset (`crates/engine/src/cmd/solids/look.rs`), so scripts, the command line and MCP reach them too.
  - `vpoint.top`, `vpoint.bottom`, `vpoint.left`, `vpoint.right`, `vpoint.front`, `vpoint.back`, `vpoint.swiso`, `vpoint.seiso`, `vpoint.neiso`, `vpoint.nwiso`.
  - `vscurrent.2dwireframe` … `vscurrent.xray`.
- **Viewport controls.** At the top left of the 3D view, `[-][SE Isometric][Realistic]` (`crates/ui-egui/src/canvas/view3d_overlay.rs`). Each bracket is a menu:
  - `[-]` shows or hides the ViewCube and goes to the plan view.
  - The view menu lists the ten presets, and shows *Custom View* when the view is between them.
  - The style menu lists the nine visual styles.
- **ViewCube.** At the top right, a cube drawn in code that turns with the view.
  - Its faces carry the labels TOP, FRONT, RIGHT and so on.
  - Each face is cut into nine spots, which gives 26 views (6 faces, 12 edges, 8 corners). A click on a spot runs VPOINT from there.
  - Dragging the cube orbits the view.
  - The compass ring (N, S, E, W) lies on the XY plane under the cube.
  - The Home button goes to SE Isometric.
  - The right-click menu has Home, Plan View and Hide ViewCube.
  - The cube follows the ViewCube setting (`ui.toggle.viewcube`; View ▸ ViewCube ▸ On and Off are `ui.viewcube.on` and `ui.viewcube.off`), the same setting as in the plan view. The View tab's View Cube button is lit while the cube shows.
- **Navigation bar.** On the right, under the ViewCube: Zoom Extents, Zoom In, Zoom Out and Orbit. Panning is the middle button, as in the plan view.
- **Left out, for lack of commands.** These panels from AutoCAD are not there: Surface, Mesh, Coordinates, Model Viewports, Lights, Materials and Render. Pyramid, Sweep, Loft and Presspull are missing as well. The 3D view has no UCS of its own and belongs to model space, not to a viewport.

Not done yet:
- A view per tiled viewport and per layout viewport (the 3D view is model space's only).
- Object snaps and grips in the 3D view.
- Sub-object selection (Ctrl+click on a face, edge or vertex). FILLETEDGE, CHAMFEREDGE and SOLIDEDIT Shell already pick along the line of sight of the current view.
- UCS on a face.
- A GPU path.
- The "smooth at 10,000 faces in the browser" acceptance, which has not been measured.

### S0 spike: measurements and the three checks

Measured on an Apple M4 (10 cores).

| Measure | Without `solids` | With `solids` |
|---|---|---|
| Cold build of the kernel chain (`draftcraft-solid` with `kernel`, which includes solidcore; dev profile with dependencies at opt-level 2) | — | 2 min 21 s (141 s wall, 889 s CPU) |
| Release binary `draftcraft` (macOS arm64) | 61.4 MB | 105.8 MB (+44.4 MB) |
| `draftcraft-web` wasm (release, `wasm32-unknown-unknown`, before wasm-opt) | 53.8 MB | 105.3 MB (+51.5 MB) |
| `cargo xtask ci` | as before | `cargo xtask ci --solids` adds clippy and the tests with the feature on, plus a wasm32 check of the kernel |

The three checks from the advisory's section 5:

1. **Units and scale.** `crates/solid/src/tests.rs::units_and_scale` runs the same part at three scales and far from the origin, and the answers agree relative to the part's size:
   - at 1/100 scale, within 1e-3;
   - at 1 and at 1000, within 1e-4;
   - at survey coordinates, within 1e-3.

   Each body is held near its own origin with a placement, as the advisory expected.

   The kernel has no unit and gets the drawing's own numbers: nothing is converted while modelling, only on the way in and out of a file. `crates/solid/tests/units.rs` makes seven parts in seven units, made in the unit, brought in from millimetres, and written in millimetres and read back. From microns to metres, inches and feet included, the volume is off by at most 2e-11 of itself. A part of ordinary size drawn in **kilometres** is refused or wrong, because the kernel's fixed tolerance (1e-5 units) is then 10 mm. The sizes of the units are in one table, `draftcraft_doc::dimunits::insunits_mm`, used by STEP, ACIS, NC1, PDF underlays, geographic locations, INSERT and external references (dimensions have their own list of five units).
2. **Panics in the browser.** solidcore runs every call inside its session, which turns a panic into an error with `catch_unwind`. On `wasm32-unknown-unknown` a panic aborts, so that guard (and DraftCraft's own `guard.rs`) does nothing there. A kernel panic in the browser ends the app, where on desktop it would become an error. **So the web build keeps `solids` off** (open question 1). The kernel builds for wasm: see the wasm row above.
3. **Determinism.** `crates/solid/src/tests.rs::determinism` repeats the same operations and gets byte-identical bodies. Undo and the tests compare drawings, so this matters. `Body::encode` writes the form a decoded body writes, so a solid opened and saved again keeps its bytes (`native_round_trip_is_exact`).

### Decisions

- **The kernel: solidcore**, the crates `solidcore-ops`, `solidcore-convert`, `solidcore-record`, `solidcore-tess` and `solidcore-step` as git dependencies pinned to `tangency-labs/solidcore` `5dc40ae` (Apache-2.0; the kernel of SolidCraft's nightly build of 2026-12-25; how it was moved there and what changed: "Moving to another version of the kernel" below). Choosing solidcore is the owner's decision of 2026-11-14 and replaces SolidCraft's truck-based kernel (`withshalom/solidcraft` `d11d268`), which the branch used first. The facade's API did not change, so the document model, the file form, the engine and the UI are the same with either kernel.
  - What solidcore brings: primitives, extrude (with draft), revolve, exact booleans, fillets and chamfers (`blend_ordered`), shell, slicing, exact mass properties with the inertia tensor (so MASSPROP now reports moments), point classification, contact tests, a native `.smb` format and a display mesher.
  - Not used from it: its hidden-line module (`solidcore-hlr`, new in December 2026). FLATSHOT's projection is DraftCraft's own (see S6).
  - Its positive shell thickness grows the body outward; the facade passes it negated, so a shell's walls go inside as in AutoCAD.
- **The ACIS record layer** (owner's call 3):
  - **cadmpeg-asm** (Apache-2.0, v0.6.12) reads ACIS: it frames every dialect and decodes the records. It is a dependency of `draftcraft-solid` under `kernel`, like solidcore (`cargo xtask layers` keeps both kernel families, `solidcore*` and `cadmpeg*`, inside that crate).
  - Writing is DraftCraft's own (`crates/solid/src/acis/write.rs`, `model.rs`): SAT save format 400 and SAB save format 700 from solidcore's STEP entities, from Spatial's published record layouts as cadmpeg-asm's grammar reads them back (the tests read every written file back through it).
  - **acadrust** (MPL-2.0) is out. DraftCraft no longer depends on it: the DWG writer replaced it.
- **The interim DWG/DXF form** is mesh plus exact body (owner's call 4), as described under Saving. The body bytes are solidcore's `.smb`; the XRECORD layout is unchanged.

### Moving to another version of the kernel

The facade hides the kernel, so a new version changes no other crate. What it can change is the shape of a solid. `crates/solid/examples/kernel_compare.rs` measures that: it makes a solid with every operation DraftCraft offers, at 1:1, at 1/25.4, far from the origin and 1,000 times larger, and prints its measures, what is left of it after `.smb`, STEP and ACIS, and the ACIS records it takes, one line for each. Then come 200 random booleans, 150 random fillets and chamfers, 400 booleans of solids on a grid, which often touch, 100 parts built up of these, 120 pairs and 60 threes of solids that touch, each changed in the body they make together and by itself, and 160 bodies of two solids, most of which touch, combined with a third. Last come a body of a hundred pieces and a plate with 400 holes: here the time counts (measuring too much made such a body take seven times as long, and only this showed it).

1. With the current version: `cargo run -p draftcraft-solid --features kernel --example kernel_compare -- old-bodies > old.tsv` (or in N parts at once, `-- old-bodies 0/3`, `1/3`, `2/3`), and the file sets with `step_corpus`, `nc1_corpus` and `dwg_corpus` (`crates/io/examples`). Keep the programs: the next build overwrites them.
2. Set the new commit in `Cargo.toml` (five lines), `NOTICE` and `ATTRIBUTION.md` (the list of its crates may have grown: `cargo tree -p draftcraft-solid --features kernel`), and read the kernel's own `LICENSE`, `NOTICE` and `ATTRIBUTION.md` for new material. Every package it brings must be on the licence list (`cargo xtask assets`).
3. With the new version: the same runs, and `kernel_compare -- --read old-bodies`, which opens what the old version saved.
4. `kernel_compare -- --diff old.tsv new.tsv` says what differs. A solid that was made and now isn't, a volume that moved by more than the kernel's tolerance, or a file that no longer opens has to be understood before the version is taken.
5. `cargo xtask ci --solids`, which also builds the kernel for the browser.

### Open questions

1. **Panics on wasm.** How does solidcore's own browser build survive a kernel panic when `catch_unwind` can't catch it? Is there a panic-free mode, or a plan for one? Until then the web build keeps `solids` off.
2. **API stability.** `tangency-labs/solidcore` is a read-only mirror of the folder `solidcore/` in `tangency-labs/solidcraft` (on 2026-12-25 the two held the same files, bit for bit). No function DraftCraft calls changed in the 2,194 commits between 2026-12-02 and 2026-12-25; four structs we fill got new fields. SolidCraft's releases are cut from a branch the mirror doesn't have, its nightly builds are in the mirror. Is there a release to pin instead of a commit?
3. **Shell limits.** Which bodies is SOLIDEDIT shell expected to handle (curved faces, several removed faces)? What should a user see when it can't?

### Next steps

The full list of what is still missing compared with AutoCAD, with the order to do it in, is `3D-roadmap.md` at the repository root.


1. ACIS: check NURBS faces in AutoCAD (both ways are written); several lumps per 3DSOLID, REGION and BODY.
2. S4 remainder: a view per viewport, snaps in 3D, face and edge picking, a GPU path, and measuring the 10,000-face acceptance.
3. PRESSPULL, SWEEP, LOFT, THICKEN; STL export (STEP is done: "STEP files" above).

---

## The advisory

### Solid modelling in DraftCraft with SolidCraft's kernel: advisory

Written 2026-11-09. Status: **S0, S2, S3 and S6 done; S4 in part, on solidcore instead of SolidCraft's kernel (see Status above).** Checked against `withshalom/solidcraft` at `d11d268` (v0.27.0) and `withshalom/draftcraft-app` at `3d1cf5e` (v2.0.2). Read with `claude/PLAN-ONE-MODEL.md` and `claude/DWG-READER-ROADMAP.md`; this plan adds to them and changes neither.


#### 1. The question: does DWG fidelity come first?

No. Three separate layers are involved, and only one of them is new work.

| Layer | What it is | State today |
|---|---|---|
| A. DWG/DXF container | The 3DSOLID record, and where its geometry blob is kept in the file | Carried through untouched on the DXF and acadrust path. Planned for the native reader (roadmap phase 3, item 10). |
| B. ACIS content | The solid itself: faces, edges and surfaces written in ACIS SAT (text) or SAB (binary) inside that blob | **Not understood by anything in DraftCraft or SolidCraft.** This is the gap. |
| C. Kernel | Code that builds and edits solids | SolidCraft has it. It speaks its own format and STEP, not ACIS. |

So the accurate version of your two readings:

- **Layer A is fidelity work you already planned.** It makes DraftCraft *keep* solids that are in a file. It does not make them editable, and the kernel isn't needed for it.
- **Layer B is the new development.** A translator between ACIS data and the kernel's bodies. Without it, a solid made in DraftCraft can't be saved as a real DWG solid, and a solid from a file can't be edited.
- **The DWG code needs only a small extension for 3D** (section 7). The large piece, the ACIS translator, sits beside the DWG code, not inside it.
- **The kernel doesn't have to wait for either.** It can come in first, with solids saved in ways that don't need ACIS (section 8, stage S3).

One correction to what I said earlier: the ACIS writer doesn't strictly need the native DWG writer. Today's save path (model → DXF → acadrust) already writes the data-store records back, so a new solid's ACIS blob could travel that way too.

#### 2. What the repos show

##### SolidCraft

- **`crates/kernel`** (about 95k lines, 906 tests) is the whole solid-modelling boundary. It depends only on `solidcraft-geom` (about 26k lines) and the truck crates. No truck type appears in its public API.
- **Operations:** `extrude`, `revolve`, `sweep`, `loft`, `box_solid`, `cylinder`, `sphere`, `torus`, `boolean`, `fillet`, `chamfer`, `shell`, `draft`, `split_by_plane`, `thicken`, `transform`, `measure_mass`, plus surfaces (`extrude_sheet`, `stitch`, `trim`, `offset_surface`).
- **Formats:** STEP in and out, IGES in and out, and an exact native binary body format (`encode_native_body` / `decode_native_body`, magic `SCBREP04`).
- **No ACIS.** `docs/step-import.md` says `.sat`/`.sab` files are not read yet. cadmpeg has a `sat` codec that SolidCraft deliberately leaves switched off.
- **Drawing support in `geom`:** `hlr` (exact hidden-line removal), `section` and `drawing_view`. These work on the portable B-rep, not on truck types.
- **Patched truck.** `vendor/` holds truck-geometry, truck-shapeops, truck-stepio, truck-meshalgo and matext4cgmath with local fixes, wired in by `[patch.crates-io]`.
- **Safety:** every call into truck runs under `guard`, which turns a panic into an error. Rayon on desktop, serial on wasm. A browser app already ships.
- **Licence:** MIT OR Apache-2.0; truck is Apache-2.0. Same as DraftCraft.
- **Versions:** Rust 1.95, edition 2024 and wgpu 30 in both repos. egui is 0.36 in SolidCraft and 0.37 (a patched fork) in DraftCraft.

##### DraftCraft

- **No solids yet.** `ROADMAP.md` says there is no 3D modelling, and lists "the first 3D commands" as a next step.
- **Solids are opaque.** 3DSOLID, BODY and foreign REGION are kept as `EntityKind::Unknown`. Their geometry in 2013+ files lives in the data-store section (`ACDSDATA`), which `doc::foreign::data_store` keeps as read and writes back (`io/tests/it/acis_data_store.rs`).
- **The native DWG codec names the types only.** `crates/dwg/src/read/object.rs` names REGION and 3DSOLID. I found no code in `crates/dwg` that decodes their record or reads the data-store section, so today that section comes through the acadrust path.
- **Regions are DraftCraft's own.** `Region` is a set of 2D loops. UNION, SUBTRACT, INTERSECT and MASSPROP already exist for regions. On save, a region is written as closed polylines with `DRAFTCRAFT` xdata, because `dxf_region.rs` treats ACIS as undocumented. That is a useful precedent (stage S3).
- **Interaction is 2D.** Entities decompose into `Prim`s built on `Vec2`. Snapping, selection, trimming and rendering all read those. Some entities hold 3D points (`Polyline3d`, `Face3d`, `PolyfaceMesh`, `Helix`).
- **Rules that bear on this:** crate layering (`cargo xtask layers`: L0 `geom`, `dxf` → L1 `doc` → L2 `render` → L3 `io` → L4 `engine` → L5 `ui-egui`), no panics, `unsafe_code = "forbid"`, and from `PLAN-ONE-MODEL.md`: no phase may make open slower, and no new runtime dependency in the open/save path.

#### 3. Recommendation

1. **Use SolidCraft's `kernel` and `geom` crates, and nothing above them.** SolidCraft's `doc` and `engine` are a parametric feature timeline. Bringing them in would be a second model, against the one-model rule.
2. **Keep every solid's original ACIS bytes, and write them back unchanged unless the solid was edited.** Fidelity then never depends on how good the translator is.
3. **Decode lazily.** Opening a file never calls the kernel. A solid is translated only when it is edited or needs a display the file didn't supply.
4. **Build the ACIS translator in tiers, writer first.** Writing only has to cover what DraftCraft's own commands can produce. Reading has to cope with anything AutoCAD wrote.
5. **Ship the drafting payoff early.** Hidden-line and section views from solids, as real 2D entities, is where a drafting product gains most from a kernel.

Alternatives considered:

| Option | Why not |
|---|---|
| Use truck directly | Loses SolidCraft's fixes, guards, fillets and 906 tests. |
| OpenCascade | C++ and LGPL: breaks pure Rust, forbid-unsafe and the browser build. |
| Write a kernel in BlackCAD's `cad_core` | Years of work that already exists under a compatible licence. |

#### 4. Where it sits in DraftCraft

| Crate | Layer | Holds |
|---|---|---|
| `draftcraft-acis` (new) | L0 | ACIS record streams: SAT text and SAB binary, read and write. No kernel, no `doc`. The same role `draftcraft-dxf` has for DXF. |
| `draftcraft-solid` (new) | L0 | A thin facade over `solidcraft-kernel`: the body type, the operations DraftCraft uses, tessellation, edge extraction, and the mapping between ACIS records and bodies. Converts between `draftcraft-geom` and `solidcraft-geom` vectors here and nowhere else. |
| `draftcraft-doc` | L1 | A new `EntityKind::Solid3d` (the name `Solid` is taken by the 2D SOLID entity), and later `Surface`. |
| `draftcraft-render` | L2 | Edges and silhouettes as `Prim`s; later a shaded mesh. |
| `draftcraft-io` | L3 | DXF and DWG mapping for the 3DSOLID record and its data-store record. |
| `draftcraft-engine` | L4 | Commands. |
| `draftcraft-ui-egui` | L5 | View direction, orbit, visual styles. |

**Why a facade.** Only `draftcraft-solid` names the kernel. The kernel can then be pinned, patched or replaced without touching `doc` or the engine, and `xtask layers` needs one new entry.

**The entity.** `Solid3d` holds:
- the original ACIS bytes and their form (SAT or SAB), if it came from a file;
- the decoded body (`Arc`, filled on demand), so undo snapshots stay cheap;
- an `edited` flag: clear means the original bytes are written back exactly;
- the display wires the file supplied. The DWG record carries wireframe and silhouette data (ODA spec 18.1.39), so an unedited solid can be drawn without decoding it.

#### 5. Bringing the kernel in

- **Pin a commit of your fork**, `withshalom/solidcraft`, as a git dependency. Same gate as `withshalom/cadcraft`: you decide which upstream changes enter the fork.
- **Repeat the truck patches in DraftCraft's root `Cargo.toml`.** Cargo ignores a dependency's own `[patch]` section; the root manifest already notes this for craft-pdf. The patch entries point at the vendored crates inside the solidcraft repo. Confirm this resolves in the spike.
- **Don't take SolidCraft's `gpu` or `ui-egui` crates.** They are on egui 0.36 and SolidCraft vendors its own egui-wgpu. Both repos use wgpu 30, so shaders and techniques can be adapted.
- **Put it behind a cargo feature** (`solids`) until the cost is measured: build time, binary size, wasm size.
- **Attribution:** add truck and SolidCraft to `ATTRIBUTION.md` and the third-party licence list.

Things to verify in the spike:

- **Units and scale.** SolidCraft's drawing code speaks in millimetres. DraftCraft drawings are in whatever units the file uses, sometimes far from the origin. Check how kernel tolerances behave on an inch drawing, a metre drawing, and one at survey coordinates. Likely answer: hold each body near its own origin, with a placement transform.
- **Panics in the browser.** `guard` relies on catching a panic. Confirm how SolidCraft's web build handles that, and that DraftCraft's wasm profile matches.
- **Determinism.** The vendored truck fixes include making boolean results come out in a stable order. Confirm results are stable across runs, since undo and tests compare drawings.

#### 6. The ACIS translator

##### What is publicly known

- **SAT is documented.** Spatial published the save-file format for ACIS 4.0 and 7.0. SAB holds the same data elements in binary.
- **AutoCAD's dialect moved on.** Autodesk's ShapeManager grew out of ACIS. The ODA notes that from version 20800 AutoCAD uses modified SAT and SAB, that Spatial versions above 700 are incompatible with DWG, and that data downgraded to version 700 is usable.
- **One body per entity.** The ODA notes a DWG entity holds a single body.
- **The container side is in the ODA spec** already in this Project (18.1.39): version 1 is SAT text with a simple character substitution; version 2 is SAT or SAB inline; SAB ends with a fixed end marker.

So **version 700 is the writer's target**: documented, and accepted by DWG readers. The reader must accept newer dialects too.

##### Existing Rust code to evaluate (not yet reviewed)

- **acadrust** (MPL-2.0, already a dependency, used unmodified). Its docs describe SAT and SAB parsing and writing, and builders for box, wedge, pyramid, cylinder, cone, sphere and torus. Per your rule, MPL code may be *used* but never copied into MIT/Apache files.
- **cadmpeg-asm.** Its docs describe parsing and writing ShapeManager record streams. Confirm its licence before use; the cadmpeg crates SolidCraft uses are Apache-2.0.
- **cadmpeg's `sat` codec**, which SolidCraft leaves off. Worth asking upstream why.
- **Never read GPL sources** (LibreDWG) for this. That rule stands.

Either library could supply the record layer, leaving DraftCraft to write only the mapping to kernel bodies. Decide after reading them (owner's call 3).

##### Writer tiers (kernel body → ACIS 700)

| Tier | Covers | Unlocks |
|---|---|---|
| W1 | Planar faces, straight edges | BOX, WEDGE, EXTRUDE of straight-sided profiles, booleans between them. Also real REGION entities, replacing the polyline stand-in. |
| W2 | Cylinder, cone, sphere, torus; circular and elliptical edges | CYLINDER, holes, REVOLVE, EXTRUDE of arcs, straight fillets and chamfers |
| W3 | NURBS surfaces and curves | LOFT, SWEEP, variable fillets, anything free-form |

**The main technical risk is here.** truck's booleans produce intersection curves as approximations (SolidCraft's `vendor/README.md` says so). ACIS expects edges to lie on their faces within a tight tolerance. For W1 and W2 the writer should **recompute each edge exactly from its two faces** (plane and plane give a line; plane and cylinder give a circle or ellipse) and not export the approximated curve. The kernel already classifies faces and edges (`face_surface`, `edge_circle`, `planar_face`), which gives the writer what it needs. W3 has no such shortcut and needs testing against AutoCAD.

**Acceptance per tier** (your black-box check): AutoCAD and TrueView open the file with no recovery prompt, and AutoCAD's MASSPROP volume and centroid match the kernel's `measure_mass`.

##### Reader tiers (ACIS → kernel body)

| Tier | Covers |
|---|---|
| R1 | Planar bodies |
| R2 | Analytic surfaces |
| R3 | Spline surfaces, and procedural ones (blends, offsets, sweeps) |

- **R3 is the long tail.** A possible shortcut, to verify: procedural surfaces often carry a NURBS approximation alongside their definition, which could be read in their place.
- **Fallback rule.** A body that can't be translated exactly stays opaque: shown, moved, copied, saved byte for byte, but not edited. The user is told why. Nothing is guessed.
- **Round-trip test.** Read, write, read again, and compare volume, area and topology counts.

#### 7. What the DWG and DXF code needs

Small next to section 6, and mostly already on the roadmap:

- [ ] **Native reader:** decode the REGION/3DSOLID/BODY record (ODA 18.1.39): the inline ACIS data for older versions, the wireframe and silhouette data, and the history handle.
- [ ] **Native reader:** read the data-store section for 2013+ files, where the geometry lives. I found no reader for it in `crates/dwg`.
- [ ] **Native writer:** write the record and its data-store record for 2018.
- [ ] **New solids:** allocate a handle, write a data-store record bound to it, and extend the schema records if the file had none.
- [ ] **Class-defined 3D objects carried through:** SURFACE and its kinds, MESH, solid-history objects. These belong with roadmap phase 3, item 12.
- [ ] **DXF:** the same record on the DXF side. Pre-2013 DXF holds SAT text in the entity; 2013+ uses the data store (`sat_text_dropped` already reports that case).

#### 8. Stages

Sizes are relative: S, M, L, XL.

| # | Stage | Size | Done when |
|---|---|---|---|
| S0 | **Spike.** Branch, add the kernel behind a feature, extrude a rectangle, tessellate, print volume. | S | Builds on desktop and wasm; build time, binary and wasm size recorded; section 5's three checks answered. |
| S1 | **Carry solids natively.** Section 7's reader and writer items. No kernel. | M | A file with solids opens through the native reader and saves with every ACIS blob byte-identical. |
| S2 | **Model and wireframe.** `Solid3d` in `doc`; edges drawn as `Prim`s projected to the current view, from the file's wires or the kernel's edges. | M | Solids show, select, snap, move and copy in the existing 2D pipeline; open time on the 200k-entity benchmark unchanged. |
| S3 | **Create and edit, saved without ACIS.** First commands (below). Solids saved exactly in DraftCraft's own format with `encode_native_body`; STEP export. In DWG/DXF: a mesh AutoCAD can see, plus the exact body in an extension-dictionary record so DraftCraft reopens it as a solid. The save-loss notice says so. | L | Make, edit, save, reopen in DraftCraft: identical body. AutoCAD shows the mesh. |
| S4 | **3D view.** View direction per viewport, orbit, hidden and shaded styles, face and edge picking, UCS on a face. | L | Orbit and shade a 10,000-face model smoothly on desktop and in the browser. |
| S5 | **ACIS writer** W1 → W2 → W3. Replaces the S3 mesh tier by tier. | XL | Per tier, the AutoCAD acceptance in section 6. |
| S6 | **Drawings from solids.** FLATSHOT-style and section views through `hlr` and `section`, output as ordinary lines, arcs and hatches. | M | A projected view of a test part matches hand-checked geometry; uncertain edges are reported, not guessed. |
| S7 | **ACIS reader** R1 → R2 → R3. Existing solids become editable. | XL | Per tier, the round-trip test; untranslatable bodies stay opaque. |

**First commands (S3), by AutoCAD name:**

| Command | Kernel call |
|---|---|
| BOX, CYLINDER, SPHERE, TORUS | `box_solid`, `cylinder`, `sphere`, `torus` |
| EXTRUDE, PRESSPULL | `extrude`, `extrude_tapered` (from closed polylines and splines, circles, ellipses, regions) |
| REVOLVE | `revolve` |
| UNION, SUBTRACT, INTERSECT | `boolean` (extending the region commands that exist) |
| SLICE | `split_by_plane` |
| FILLETEDGE, CHAMFEREDGE | `fillet`, `chamfer` |
| SOLIDEDIT shell | `shell` |
| MASSPROP, INTERFERE | `measure_mass`, `meets` |
| Later: SWEEP, LOFT, THICKEN | `sweep`, `loft`, `thicken` |

Each keeps DraftCraft's command front half (names, aliases, prompts, ribbon) and adds only a back half.

**Order against the DWG roadmap:**

- **S0** any time. It is isolated and answers the cost questions.
- **S1** is roadmap phase 3 items 10 and 12 done properly. It belongs inside the reader work, not after it.
- **S2 onward** after the native reader takes over (roadmap phase 8), so the entity lands in a settled model.
- **S5** can use today's DXF → acadrust save path. It does not have to wait for the native writer.
- **S6** needs only S2 and S3. It can ship before any ACIS work.

#### 9. Risks

| Risk | Effect | Answer |
|---|---|---|
| AutoCAD rejects written ACIS | No DWG solids from DraftCraft | Tiers; exact edges for W1/W2; S3's mesh-plus-exact-body stays as the fallback |
| Kernel fails on a boolean or fillet | Command fails | `guard` returns an error; the command reports it and changes nothing |
| Kernel tolerances at odd units or large coordinates | Wrong or failed results | Spike check; local frame per body |
| Binary and wasm size, build time | Slower builds, bigger download | Measure in S0; cargo feature |
| Slower open | Breaks a standing rule | Lazy decode; benchmark gate at S2 |
| Upstream SolidCraft changes the kernel API | Pin breaks | Facade crate; pinned fork |
| ShapeManager dialects the reader doesn't know | Some solids not editable | Opaque fallback; never rewritten |
| Scope: this is a second product's worth of work | DWG fidelity slips | S0 and S1 only until the reader switch-over |

#### 10. Owner's calls

1. **Does SkryxDev agree?** This adds a large dependency and a model entity to the shared repo. Options: behind a feature in the shared repo, or on your fork until S3 works.
2. **Kernel as a git dependency on your fork** (recommended, like craft-libs) or copied into the DraftCraft repo.
3. **ACIS record layer:** acadrust's, cadmpeg-asm's, or our own `draftcraft-acis`. Decide after reviewing the first two.
4. **S3's interim DWG form:** mesh plus exact body (recommended), or refuse to save solids to DWG until S5.
5. **Is 3D in scope for DraftCraft's identity** as a drafting product, and how far: solids for drafting (through S6), or a full modeller (S7 and free-form)?

#### Sources

- `withshalom/solidcraft`: `crates/kernel/src/lib.rs`, `crates/geom/src/hlr/mod.rs`, `vendor/README.md`, `docs/step-import.md`, `ROADMAP.md`
- `withshalom/draftcraft-app`: `crates/doc/src/entity.rs`, `crates/doc/src/foreign.rs`, `crates/io/src/dxf_region.rs`, `crates/io/tests/it/acis_data_store.rs`, `crates/dwg/src/read/object.rs`, `AGENTS.md`, `ROADMAP.md`
- Open Design Specification for .dwg files, 18.1.39 (in this Project)
- [ODA: Native and modified .sat and .sab file versions](https://opendesign.com/node/1285)
- [SAT Save File Format (Spatial, via Paul Bourke)](https://paulbourke.net/dataformats/sat)
- [acadrust `entities::acis`](https://docs.rs/crate/acadrust/0.3.4/source/src/entities/acis/mod.rs)
- [cadmpeg-asm](https://docs.rs/cadmpeg-asm)
- [CAD Exchanger: ACIS format overview](https://cadexchanger.com/blog/3d-formats-overview-acis/)
