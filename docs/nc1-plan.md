# NC1: the plan

The `NC1` branch makes DSTV NC files (`.nc1`) a first-class way out of DraftCraft. Today an NC1 file
opens and imports, and NC1OUT writes a plate from a 2D drawing, but nothing that was opened can be saved
back, and the drawing has no idea which geometry is a part, a hole or a marking. This plan is the order of
the work, one pull request per step into `NC1`, merged by the owner in ascending order; `NC1` goes to
`main` when the owner decides it is ready.

`docs/dstv.md` describes the code as it is.

## Where things stand (December 2026)

| | Today |
|---|---|
| Open, import | Done. With 3D solids (every package) the part opens as **one 3D solid**: each face extruded through its thickness, the faces joined, holes, slots and cut-outs cut through. Without solids, or when the solid can't be built, each face is drawn flat (polylines and circles), the faces stacked. |
| What the drawing keeps of the part | Step 1: the file's whole text, as XDATA (`DRAFTCRAFT_NC1`) on the part's first entity, kept in DWG and DXF (files up to 15 000 bytes, AutoCAD's xdata limit). Before it: nothing but geometry. The header (order, drawing, phase, piece, grade, quantity, profile, sizes), markings (`SI`), scribing (`KO`, `PU`, `KA`), bevels and other blocks go to read notes. |
| Write | NC1OUT only: a **flat plate** from 2D: the largest closed polyline (or the one picked) is the outline, closed polylines inside it the cut-outs, circles inside it the holes; the thickness and the header fields are asked for. Profiles (beams, channels, angles, tubes) can't be written. |
| Save As `.nc1` | Step 1: offered for a drawing that keeps a part, and writes the file back byte for byte while model space is still what the part opens as; an edited part is refused (step 4 rebuilds it). Other drawings are refused with a reason pointing to NC1OUT. |
| Code | `crates/dstv` (reader, writer, plate and member, the same code as D.E.V.'s NC1 plugins for SolidCraft), `crates/io/src/nc1.rs`, `crates/engine/src/cmd/nc1out.rs`. |

## The idea: a part knows it is a part

An NC1 file is one steel part for a machine, not a drawing. To write one, DraftCraft needs to know which
geometry is the part and what the machine should do with each piece of it. That knowledge is **part
data** (what the part is) and **CAM data** (what each feature is to the machine), kept on the geometry
itself so it survives saving as DWG and DXF and other programs (SteelCraft) can read it.

- **Part data**, on a 3D solid or on a plate's outline polyline: order, drawing, phase, piece mark,
  steel grade, quantity, profile and its code, thickness. Kept as XDATA under DraftCraft's registered
  application name, so a DWG or DXF carries it and AutoCAD keeps it untouched.
- **CAM data**, on the features: a circle is a drilled hole, a punched hole or a punch mark; a closed
  polyline is a cut-out or an outline; text is a marking (`SI`); a line is scribing (`KO`). Set per
  object, or by a **layer map** (layer `HOLES` → drilled, `MARK` → marking...), stored in the drawing,
  with defaults the owner picks.

## Steps

1. **Keep the part when an NC1 file opens.** The part's header and the blocks the drawing doesn't
   draw (markings, scribing, bevels, end cuts) are kept as part data on the solid (or the flat
   outline), not only as read notes. Save As `.nc1` of an opened part that wasn't edited writes the
   file back as it was read (the writer already round-trips: a part read and written reads again as the
   same part). Test: read, write, read again, equal parts; DWG and DXF keep the part data.
2. **Part data in the interface.** A "Steel part" section in the Properties palette for a solid or an
   outline: the header fields, editable. NC1OUT reads them instead of asking when they are there. Save
   As `.nc1` is offered when the drawing has a part (`save_as_types`), and writes it.
3. **CAM data and the layer map.** Per-object feature kinds (hole: drilled, punched, punch mark; text:
   marking; line: scribing) and the drawing's layer map. NC1OUT and Save As write holes, markings and
   scribing from them. The flat drawing of an opened part puts each feature on its mapped layer, so an
   opened file and a drawn one look and save alike.
4. **A plate from a 3D solid.** A solid that is a plate (two parallel planar faces at a constant
   thickness, every other face perpendicular to them) is written as a plate: outline, cut-outs and
   holes found on its faces with exact geometry (no mesh). An edited opened plate saves its new
   geometry. Refused, with a reason, when the solid isn't a plate.
5. **Profiles.** Beams, channels, angles, tubes, tees: a solid carrying a profile's part data is
   written face by face (`v`, `o`, `u`, `h`), each face's holes and contours found on that face. Starts
   with the profiles the reader builds (`I`, `U`, `L`, `M`, `T`, plates); round sections later.
6. **Many parts at once.** One file per part, named from its piece mark, for every part in the
   drawing or the selection (like NC1OUT over a selection), with a summary of what was written and what
   was skipped and why.

Each step lands with its tests and a CHANGELOG line. Hostile input rules hold throughout: part data
read from a DWG or DXF is checked like any file data.

## Decisions (owner, 2026-12-11)

- **Part data lives in XDATA** on the part's entities, so it travels with them in DWG and DXF.
- **Layer map:** default layer names (`NC1-OUTLINE`, `NC1-HOLES`, `NC1-MARK`, `NC1-SCRIBE`), editable
  in the CAM options; an opened NC1 file puts its features on those layers.
- **Plates first:** steps 1–4 make the first release; profiles (step 5) follow as their own step.
- **Edited parts:** Save As `.nc1` keeps the header and part data and rebuilds the outline and holes
  from the edited geometry.

## Out of scope here

Nesting, machine-specific post-processing, and the SolidCraft plugins (`nc1-import-plugin`,
`nc1-export-plugin`), which share `crates/dstv` and pick up its fixes by repinning.
