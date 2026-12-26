# DSTV NC files (NC1)

DSTV NC files (`.nc1`, and `.nc` files that start with an `ST` block) describe one steel part for a
cutting or drilling machine: a plate, or a rolled profile (beam, channel, angle, tube, tee, round bar),
with its holes, slots, contours and markings. DraftCraft opens and imports them as parts
([parts.md](parts.md)), and writes parts and drawn plates.

The code is in three places:

- `crates/dstv` (L0, standalone): the reader and writer (`nc1`), the same code as D.E.V.'s NC1 plugins
  for SolidCraft; a plate worked out from a part (`plate`: outline, cut-outs, slots, holes, thickness and
  what can't be carried over); and a whole member (`member`), a rolled profile built as the plates of
  its faces.
- `crates/doc/src/parts.rs` and `parts/`: a part's flat objects on their layers, a plate worked out from
  drawn objects, and a part written as NC1.
- `crates/io/src/nc1.rs`: OPEN and IMPORT (a part block in millimetres: a plate flat, a rolled profile as
  one 3D solid with the `solids` feature, else its faces flat) and Save As `.nc1`. A drawing DraftCraft 3.5
  opened keeps the file's text as xdata (`DRAFTCRAFT_NC1`) on the part's first entity; it is still written
  back while the drawing is unedited.
- `crates/engine/src/cmd/nc1out.rs` (NC1OUT) and `cmd/parts.rs` (MAKEPART, PARTDATA, NC1IN).

## How a member is built

Each face the file describes carries its own outline (`AK`), cut-outs (`IK`) and holes (`BO`) in its
own coordinates: `x` along the member, `y` across the face. Each face is worked out as a plate of that
face's thickness, placed where the section puts it, and the face plates are joined. Copes, end cuts,
slots and holes come from the faces as the file gives them.

The member's coordinates are millimetres: `X` along it from its start, `Y` across it from the front
(the `v` side) to the back, `Z` up from its underside. The way the faces are measured was checked on
real parts (an angle's holes are gauged from its heel, a web's from its underside); no part from a
customer's file is kept in the repository.

| code | section | faces |
|---|---|---|
| `B`, `BL`, `PL`, `FL` | plate, lying flat | `v` (and `h`): the plate |
| `I` | I or H beam, web in the middle | `v`/`h` web, `o` top flange, `u` bottom flange |
| `U` | channel, web at the front | `v`/`h` web, `o` and `u` flanges reaching back |
| `L` | angle, heel at the front underside | `v` the upright leg, `u` the lying leg |
| `M` | rectangular or square tube | `v` front, `h` back, `o` top, `u` bottom walls |
| `T` | tee, stem down | `v`/`h` stem, `o` flange |
| `RU`, `RO` | round bar, round tube | the length only |

## What is not carried over (read notes)

- Edge bevels (weld preparation) are cut square.
- Root fillets and tube corner radii are built square.
- A round bar's or tube's holes and contours are not cut yet.
- Bend lines (`KA`) and other blocks are listed as read notes, not drawn. On a rolled profile that is a 3D
  solid, markings (`SI`, `KO`, `PU`) and punch marks are listed too; a flat part has them on its layers.
- Profile codes other than those above (`C`, `SO`, ...) are refused with a reason.

## NC1OUT

For parts, NC1OUT writes a file for each ([parts.md](parts.md)). For a plate that is only drawn,
`nc1out {thickness, path?, outline?, piece?, order?, drawing?, phase?, grade?, quantity?}` writes the
largest closed polyline in model space (or the one given) as the plate's outline, the closed polylines
inside it as cut-outs and the circles inside it as holes, in millimetres, moved so the plate's lower left
corner is at 0,0. From the ribbon it asks for the file, then the thickness and the outline at the command
line.

## Decisions (owner, 2026-12-03)

- All of it (the reader, the flat drawing and the solid builder) goes to the `3D` branch and ships
  with 3D.
- An NC1 part does not go through a STEP file: it is built with the kernel's `extrude` and `boolean`
  directly, and saved like any solid (DraftCraft's ACIS writer, a 3DSOLID in DWG and DXF). STEP is an
  optional output (EXPORT).

The questions the first plan left open until real files arrived are settled by the files: the `ST`
fields are read as the plugins read them (a plate's width and thickness may sit in different fields;
the thinnest that fits is the thickness); a slot is a `BO` line with `l` after its depth, its run and an
angle; an arc is the radius on the corner it leaves, positive counter-clockwise; bevel fields follow
the radius in pairs; each face's coordinates are as in the table above.

The files round to 0.01 mm. Near a half circle that moves an arc's centre by far more than the rounding
(a radius of 11.905 written as 11.91 makes a slot end 0.34 mm too shallow), so an arc whose chord is its
diameter to within the rounding is read as a half circle. So is one whose ends are up to 0.05 mm further
apart than its diameter: no arc of that radius reaches them, and a straight line would lose the whole
round end. DraftCraft writes no arc of more than 120 degrees: it cuts a wider one in two (`half_circles`
and `narrow_arcs` in `crates/dstv/src/plate.rs`).

## Testing on real files

`crates/io/examples/nc1_corpus.rs` and `step_corpus.rs` open every NC1 or STEP file under a folder and
print one JSON line per file. Run them on a local folder; the files themselves stay out of the
repository.
