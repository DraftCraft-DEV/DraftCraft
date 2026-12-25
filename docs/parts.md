# Parts

A part is a block. The block definition holds the part's geometry and what a cutting machine or a
nesting program has to know about it; each placed copy holds only what belongs to that copy. So every
copy follows when the part changes, and a drawing of parts stays an ordinary DWG or DXF drawing that any
CAD program opens.

## Commands

| Command | What it does |
|---|---|
| MAKEPART | Makes a part of drawn objects, in their place: it asks for the mark, the material, the grade, the thickness and the quantity. Of the edited objects of an exploded part it makes the part's new shape, and every other copy follows, or a new part under another mark. |
| PARTDATA, and the Part section of the Properties palette | Reads and sets the data of the chosen parts, and how many of each copy are wanted. Where several parts differ it says `*VARIES*`. |
| NC1IN | Brings NC1 files in as parts, a folder at a time, laid out in a grid. OPEN and IMPORT read one. |
| NC1OUT | Writes an NC1 file for each part, asking for as many as its copies do together. |
| EXPORT with `plain`, EXPORTPLAIN | Writes DXF or DWG with every block exploded and no part data, for a machine or a customer. |

What the other commands do with parts:

- **EXPLODE** gives plain geometry and says so. The outline keeps the part's mark, so MAKEPART knows it
  again; the definition and its data stay until PURGE. After an EXPLODE in another program the outline
  has no mark: MAKEPART asks for it, and whether the objects are that part's new shape.
- **REFEDIT, the Block Editor and BLOCK** change the shape and keep the data. BSAVEAS makes a part of
  its own, marked with the new block's name.
- **COPY, MOVE, ROTATE, ARRAY and MIRROR** keep the data. Mirroring a part that must not be mirrored
  gives a warning, and NC1OUT refuses the mirrored copy.
- **Paste, IMPORT and INSERT of a file** bring the part with its data. When the drawing has a different
  part of the same name the new one is numbered (`P-104 (2)`), with a note; the same part is reused.
- **WBLOCK** of a part writes a drawing that is that part, so a folder of them is a part library.
- **PURGE** of an unused part removes its data, and says so.

## Layers

| Layer | Holds | NC1 blocks |
|---|---|---|
| `CUT-EXTERNAL` | The outline | `AK` |
| `CUT-INTERNAL` | Holes, slots and cut-outs | `BO`, `IK` |
| `ETCH` | Scribed lines | `KO` |
| `PUNCH` | Punched lines and punch marks | `PU`, `BO` of diameter 0 |
| `TEXT` | Marking texts | `SI` |

MAKEPART puts the outline and the closed contours inside it on the first two (`layers: false` leaves
them), and leaves objects that are on one of the five where they are.

Lines, arcs and open polylines whose ends meet (within 0.01 mm) are joined into closed polylines first,
so a plate drawn with LINE and ARC, or brought in by another program, is a part as it is. Only two ends
are joined: where three or more meet it can't be told which way the outline runs. When lines are left
outside the largest closed contour, that contour is a hole and not the plate: MAKEPART makes the part,
says so and leaves the layers alone, and NC1OUT refuses it.

## Units

A part is stored in the units it was made in, and an NC1 part in millimetres. Its copies are scaled to
the drawing's units, so a part keeps its size in any drawing. The thickness is stored in millimetres and
shown in drawing units. A copy scaled any other way is not that part, and NC1OUT refuses it.

## In the file

`crates/part` (`draftcraft-part`, standalone, for other programs of the family too) encodes and decodes
the records; `crates/doc/src/parts.rs` puts them on blocks and entities; `crates/io/src/xrecords.rs`
carries them in the extension dictionaries of DWG and DXF files.

| Where | Key | Holds |
|---|---|---|
| The block's extension dictionary | `DEV_PART` | `DEV part 1`, then each field as its name (3) and value: text 1, number 40, whole number 90, yes or no 290 |
| The same | `DEV_NC1` | The NC1 file the part came from, byte for byte (310), whether the geometry changed since, and what its solid measured |
| A reference's extension dictionary | `DEV_PART_COPY` | The quantity, and in a nest the sheet |
| XDATA of a reference, and of an exploded outline | `DEV_PART` | The mark |

- Each record starts with its form and version. A record of a newer version is kept, written back
  unchanged and reported; a damaged one is kept and reported too. Neither can be edited.
- Fields a program doesn't know are kept.
- The records use the group codes DWG and DXF keep in an XRECORD; codes from 1000 on are XDATA's own.
- DraftCraft writes DXF 2000 and later, which hold all of it. DXF R12 has no objects section, so a
  program that saves the drawing as R12 leaves only the marks.

## NC1 files

An unchanged part is written as the file it came from, byte for byte. When only PARTDATA or the quantity
changed, its header lines change and nothing else. When the geometry changed, whoever changed it (the
file is read again and compared with the geometry before every write), a plate is written from its
geometry, and what the file had that the geometry doesn't hold is named. An edited rolled profile can't
be written.
