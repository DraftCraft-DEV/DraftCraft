# DSTV NC files (steel detailing): plan and status

Started 2026-12-03. Status: **a reader for the file's blocks exists (`crates/dstv`); nothing is wired
into OPEN, IMPORT or the 3D kernel yet.** The block layouts below are what the reader assumes; they are
checked against real drawings before anything builds on them (see "Open until files arrive").

## What the format is

A DSTV NC file (`.nc`, `.nc1`) describes **one part**: a plate or a rolled profile (I, channel, angle,
tube, flat) with its length and section, its holes, its outline and cut-outs, its markings and its end
cuts. It is an exchange format between steel detailing software and CNC beam lines and plate cutters.
Blocks start with a two-letter code at column 1: `ST` (the part's header), `BO` (holes), `AK` (outline),
`IK` (cut-outs), `SI` (markings), `EN` (end), and others the reader keeps as text (`PU`, `KO`, `KA`,
`SC`, `TO`, `UE`, `PR`, `KL`, `EX`). Lines starting `**` are comments.

## Architecture

```
NC1 text ──▶ draftcraft-dstv (parse, no kernel, L0 standalone, like draftcraft-dxf)
                │
                ├──▶ 2D drawing: the part drawn as a flat pattern and views: outline, holes, markings
                │               as ordinary entities. Needs no solid kernel.
                └──▶ 3D solid: the part as a solid. draftcraft-solid builds it with the kernel
                                       directly: extrude the section along the length, subtract the
                                       holes and cut-outs. Then it is a `Solid3d`, and the existing
                                       ACIS writer saves it as a 3DSOLID in DWG and DXF.
```

- **NC1 does not have to go through a STEP file.** solidcore reads STEP into bodies and writes bodies
  as STEP, and DraftCraft's ACIS writer already turns a kernel body into ACIS through STEP *entities*.
  But an NC1 part is built from a section, a length, holes and cuts: that is `extrude` and `boolean`
  on the kernel, with no file in between. A STEP file is an optional output, not a step on the way.
- **solidcore does not read or write ACIS.** ACIS is DraftCraft's own translator (`crates/solid/src/acis`).
  For NC1 parts (planar and cylindrical faces) the ACIS writer works and is checked in AutoCAD;
  the known AutoCAD failure is for NURBS faces only (handoff A1).
- **Where it goes:** all of it, the parser, the 2D drawing of a part and the solid builder, goes to the
  `3D` branch and ships with 3D (owner's decision, 2026-12-03). The parser needs no kernel, but it is
  released together with the rest.
- **SolidCraft and SteelCraft:** a plug-in or fork for SolidCraft would reuse `draftcraft-dstv` as it
  is (it has no dependency on DraftCraft's crates), and the builder written against solidcore's
  `extrude` and `boolean` carries over. SolidCraft's plug-in architecture is not read yet.

## What the reader does

`draftcraft_dstv::parse(text)` returns a `Part`: the header, holes, outlines, cut-outs, every other
block as text, and notes about lines it could not place. Numbers keep the letters that follow them
(`Num::suffix`). It never stops for an unknown block, caps size, lines and list lengths, and has
tests for hostile input.

## Open until files arrive

These are assumptions from the standard's general layout. A real drawing from each program that writes
NC1 settles each one:
1. The order and count of the `ST` fields, and which are optional.
2. The reference letters after coordinates (from start, from end, flange or web, etc.).
3. Hole flags: diameter suffixes, slots, countersinks, depth, tolerance.
4. Contour points: how an arc is given (radius on the next point, or a point-and-angle form), and
   weld preparation fields.
5. The face letters for each profile code, and the coordinate frame of each face.
6. Markings (`SI`), the other blocks, and files with several parts.
7. Text encoding (the reader accepts UTF-8 and falls back to one byte per character).

## Next

1. Run the reader on the files; fix the assumptions above; keep a few as test drawings
   (each with its `ATTRIBUTION.md` row).
2. The 2D drawing of a part (command `IMPORT` for `.nc1`, behind the same dialog as STEP).
3. On `3D`: the solid builder in `draftcraft-solid`, then a command.
