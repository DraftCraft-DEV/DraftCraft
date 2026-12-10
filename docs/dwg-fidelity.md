# DWG fidelity map

What DraftCraft's DWG reader and writer do with real drawings, measured on a corpus of 1,604 files
from a steel fabricator's daily work (quotes, shop drawings, laser and plasma cutting files), sent
by customers who use many different programs. The files themselves are customer data and are not
in the repository: every test this map led to uses a drawing written by the test itself.

The earlier map (`docs/dwg.md`) was built from AutoCAD's own files of one part (`mi201`) and from
DraftCraft's drawings saved as DWG. This corpus adds what those could not show: files from other
programs, older and newer versions, 3D, materials, fields, draw order, and drawings that have been
edited for years.

## Status (SitRep, 10 December 2026)

The work this map set out is on the `DWG` branch, one pull request per goal, to be merged into
`main` together. Measured again on the whole corpus with the `DWG` branch and this change:

| | Before | Now |
|---|---|---|
| Files that open (DWG and DXF) | 1,585 of 1,604 | **1,604 of 1,604** |
| DWGs read with nothing left out | 218 of 779 (R12 not read) | **511 of 789** |
| DWGs with something left out | 561 | **278** |
| Objects left out, all DWGs | 128,649 | **84,727**, 10,818 of them AutoCAD Architecture's (31 files) |
| Crashes | 0 | 0 |

| # | Goal | Files | State | Pull request |
|---|---|---|---|---|
| – | Draw order, leftovers of deleted owners, CR-ended DXF | 438, 36, 9 | Done | #160 (in `main`) |
| 1 | MATERIAL with every property, the layer's material, `$CMATERIAL` | 145 | Done | #162 |
| 2 | Round-trip defects: dimension text and measurement, tilted entities, layer-0 attributes, ~80 settings, name case, table text height, annotative scales | 194+ | Done; 4 smaller ones open (below) | #161 |
| 3 | SUN, RAPIDRTRENDERSETTINGS, PLOTSETTINGS | 142 | Done | #163 |
| 4 | FIELD and FIELDLIST | 110 | Done, except fields of table cells and attributes (21 files) | #164 |
| 5 | Associative arrays and the constraints' network (ACDBASSOC*) | 123 | **Waiting** for AutoCAD DXFs of such drawings | – |
| 6 | Smaller groups: unused IMAGEDEFs, annotative data | 44, 71 | Done | #165 |
| 6 | Smaller groups: tables' content, MText attribute context data, proxy objects, AEC | 51, 41, 39, 31 | **Waiting** for AutoCAD DXFs | – |
| 7 | 3DSOLIDs with no isolines (wireframe block without its point) | 2 (11 solids) | Done | #166 |
| 8 | A reader for R11/R12 DWG | 10 | Done | #166 |

Saving, measured on 1,435 of the files with `draftcraft-cli roundtrip` (each saved as DXF and as
DWG and reopened) on `DWG` at #175, against the same run at #170:

| | At #170 | Now |
|---|---|---|
| Open, save or reopen errors | 0 | 0 |
| Records lost, DXF → DXF / DXF → DWG | 7,929 / 3,649 | **1,646 / 1,011** |
| Records lost, DWG → DXF / DWG → DWG | 276,123 / 244,869 | **248,930** / 244,869 (mostly anonymous blocks nothing uses, dropped on purpose) |
| Objects not written, DXF → DWG | VISUALSTYLE 864, proxy 168, MENTALRAYRENDERSETTINGS 14 | proxy 168, MENTALRAYRENDERSETTINGS 14 |
| XRECORDs with a reference nulled, DWG → DWG | 1,500 (272 files) | 309 (118 files), each naming an entity the drawing doesn't have |
| DWGs whose header DIM* variables change, DWG → DWG | 245 | 40 with #176: R12 and R14 drawings gain the newer version's variables, 21 R2000 drawings gain `$DIMASSOC` |

The pull requests after #170: #171 (annotation scale references), #173 (2010 visual styles from
other programs), #174 (header variables in DXF), #175 (the header's dimension overrides), #176
(the header's dimension linetypes). `DWG-test-local.md` at the top of the repository is the
handoff for testing the branch before it merges.

What the waiting goals would add, each counted with those above it (the same way as the table in
"Reading"):

| Next | Files | Objects | DWGs whole after |
|---|---|---|---|
| ACDBASSOC* | 123 | 1,610 | 566 |
| TABLECONTENT, TABLEGEOMETRY, a table cell's block | 51 | 398 | 589 |
| ACDB_MTEXTATTRIBUTEOBJECTCONTEXTDATA | 41 | 292 | 625 |
| ACAD_PROXY_OBJECT | 39 | 853 | 660 |
| AEC_*, AECS_* | 31 | 10,818 | 674 |

The rest, under 25 files each, is listed after the table in "Reading".

**Open in the round trip:** AEC and ACAD_ASSOCNETWORK dictionary entries, which go with their objects (goals 5 and 6). A DXF saved as DWG still loses proxy objects, MENTALRAYRENDERSETTINGS and, in 14 files, the
data store (VISUALSTYLE is kept now).

**What moves the waiting goals:** each needs an AutoCAD DWG together with AutoCAD's DXF of the
same drawing at the same version, to tell what each field is. Nothing else blocks them.

## The corpus

| | Files |
|---|---|
| DWG | 789 |
| DXF, text | 730 |
| DXF, binary (44 of them named `.dwg`) | 85 |

| DWG version | Files | | Program that saved it (AppInfo) | Files |
|---|---|---|---|---|
| R12 (AC1009) | 10 | | AutoCAD | 455 |
| R14 (AC1014) | 9 | | AutoCAD LT | 140 |
| 2000 (AC1015) | 21 | | DraftSight | 43 |
| 2004 (AC1018) | 20 | | FabCAD | 33 |
| 2007 (AC1021) | 26 | | ODA SDK | 17 |
| 2010 (AC1024) | 26 | | acadrust | 13 |
| 2013 (AC1027) | 68 | | BricsCAD | 9 |
| 2018 (AC1032) | 609 | | DraftCraft (2.2–3.1) | 8 |
| | | | Teigha .NET | 7 |
| | | | IntelliCAD, ARES Commander | 3 each |
| | | | none (versions before 2004 store none) | 53 |

114 DWGs have a DXF of the same name beside them. Most are not the same drawing saved twice: they
are cutting files exported by CAM programs (R10 or 2007 DXF) or renumbered by another program, so
only a few pairs compare object by object (see "Confirmed" below).

The survey tool is `crates/io/examples/dwg_corpus.rs` (one JSON line per file: container facts,
the read, what was left out, 3D content, features used, and the twin comparison):

```
cargo run -p draftcraft-io --example dwg_corpus -- DIR [I/N] > survey.jsonl
```

and the round trip is `draftcraft-cli roundtrip DIR --out DIR`.

## Reading

No file crashed the reader. 1,585 of 1,604 files opened before this work; all 1,604 do now.

| Category | Files | State |
|---|---|---|
| DWG R11 and R12 (AC1009) | 10 | **Read now** (see "R12 DWG" below): the pre-R13 format is a file layout of its own (entity sections, table sections, no object map). |
| DXF with lines ended by a carriage return alone, some CR LF among them | 9 | **Fixed**: read (`carriage_return_line_endings_read`). |
| DWG with nothing left out | 218 of 779 | **511 of 789 now** (the R12 files among them); see below |

What a DWG still leaves out, by how many files each would make whole if it were read (each row
counts the files whole once it and every row above it are read; 511 of 789 are whole today):

| Type | Files | Objects | Whole after, or now |
|---|---|---|---|
| SORTENTSTABLE (draw order) | 438 | 4,486 | **read now** |
| MATERIAL other than AutoCAD's three defaults | 145 | 438 | **read now** |
| RAPIDRTRENDERSETTINGS, SUN, PLOTSETTINGS | 142, 71, 74 | 936, 136, 235 | **read now** |
| FIELD, FIELDLIST | 94, 110 | 3,735, 110 | **read now** (20 files keep fields of table cells and attributes, see below) |
| Other applications' extended data kept as properties | 71 | 3,405 | **not a loss**: all of it is `AcadAnnotative`, an object's annotative flag, which the annotation pass reads as the DXF reader does; the note no longer counts it |
| IMAGEDEF | 44 | 90 | **read now**: image definitions no image uses, kept and written in `ACAD_IMAGE_DICT` |
| TABLECONTENT, TABLEGEOMETRY, a table cell's block | 51, 51, 33 | 157, 157, 84 | needs AutoCAD's DXF of such a drawing |
| ACDB_MTEXTATTRIBUTEOBJECTCONTEXTDATA | 41 | 292 | needs AutoCAD's DXF of such a drawing |
| ACDBASSOC* (associative arrays, the constraints' network) | 123 | 1,610 | needs AutoCAD's DXF of such a drawing |
| ACAD_PROXY_OBJECT | 39 | 853 | needs AutoCAD's DXF of such a drawing (the data bits of 2007 and later records hold their text) |
| AEC_*, AECS_* (AutoCAD Architecture and its steel members) | 31 | | needs AutoCAD's DXF of such a drawing |

After those: an entity's plot style (23 files), a table cell's field (18), ACDBPERSSUBENTMANAGER
(17), an attribute whose block reference is gone (16), MENTALRAYRENDERSETTINGS (9), objects of
a type number the file declares no class for (`TYPE_0x1F4`…`TYPE_0x200`, 8 files of one
producer), BINRECORD (8), dynamic-block lookup actions that fail to decode (6), and single files
with BREAKDATA, VX_TABLE_RECORD, MAPRESOURCEMANAGEROBJECT, TABLETEMPLATE and center-mark actions.

Entities whose owner the file no longer has (30,544 in 36 files: 19,546 VERTEX_2D, 3,645
VERTEX_3D, and LINE, POINT, SOLID, MTEXT, ATTRIB, SEQEND, BLOCK, ENDBLK, INSERT): what deleted
blocks and polylines leave behind. AutoCAD shows them nowhere and AUDIT removes them. They were counted as left out, and the
read note said saving would lose them; they are now counted apart (`Unread::orphans`) and are not
in the note (`dwg_entity_of_a_deleted_owner_is_not_reported_as_left_out`).

### Materials

The MATERIAL decoder read a material only when every property AutoCAD's DXF leaves out at its
default was at that default, as in the three every drawing has (Global, ByLayer, ByBlock); any
other was not decoded. A layer's material (group 347) then had nothing to name, and was lost
compared with AutoCAD's own DXF of the same drawing (seen in two drawings with an AutoCAD DXF twin
of the same version). 145 files, 438 materials.

**Read now** (`crates/dwg/src/read/styles.rs`): every property of the DXF Reference's MATERIAL,
ambient, diffuse and specular colours, gloss, opacity, refraction index, the diffuse, specular,
reflection, opacity, bump and refraction maps (blend, projection, tiling, auto transform, matrix,
image file), and from 2007 translucence, self-illumination, reflectivity, the illumination model
and the channels. Each is written as AutoCAD's DXF writes it, a group only where it differs from
the value AutoCAD leaves out; the groups match AutoCAD's DXF of the same drawing. A DXF's
material is written to DWG the same way, so a DXF saved as DWG keeps it. The layer's material and
`$CMATERIAL` are kept with it (`materials_roundtrip`). 138 of the 139 files with such a
material now decode every one; the last is a block named MATERIAL1, counted by mistake. A
material whose mode is not 0 is still left out: the DXF Reference gives that field no group.

### The sun, render presets and page setups

Read now (`crates/dwg/src/read/styles.rs`), each as AutoCAD's DXF gives it:

- **SUN** from 2000 on. Its record holds the DXF Reference's groups in their order. Every one of
  the corpus's suns (2000 to 2018) reads to its last bit, with the values of AutoCAD's DXF of
  the same sun.
- **RAPIDRTRENDERSETTINGS** from 2013 on, in the order AutoCAD's DXF writes it. That order
  differs from the DXF Reference: the "predefined" flag (290) comes last, after the RapidRT part.
- **PLOTSETTINGS** from 2000 on: the plot settings part of a layout (§20.4.84). The plot view is
  a view's name in DXF and, from 2004, a handle in DWG, so the reader and writer name it by the
  drawing's views.

A sun is owned by the viewport record, view or layout viewport that names it (group 361). Both
readers now keep a sun owned that way, and the link with it. 3 of the 74 files with a page
setup keep it in a layout's extension dictionary, which is kept now (see "Round trip"). Test: `render_settings_roundtrip`.

### Fields

Read now (`crates/dwg/src/read/fields.rs`), from 2000 on, each as AutoCAD's DXF gives it:

- **FIELD** (§20.4.76): the evaluator and code, the child fields and objects, the evaluation
  flags, then the field's value, its text, and its data (named values). The DWG record gives the
  value before the data; DXF gives the data first and marks the value with
  `7 ACFD_FIELD_VALUE`. A value (§20.4.99) of 2007 and later stores a text as a byte count and
  UTF-16 bytes ending with a zero, in the data stream, not as a TV as the specification has it;
  a value whose flags say no data is stored still has `91 0` in AutoCAD's DXF. Before 2007 the
  field has a format of its own, which later versions keep in the value.
- **FIELDLIST** (§20.4.77): the drawing's fields. AutoCAD's lists name many fields the drawing no
  longer has; both writers list only the fields they write.

All 3,735 fields of the corpus (2000, 2010, 2013 and 2018 files) read to their last bit, and the
94 files keep every field they read when saved as DWG. Still left out: fields of table cells
(with TABLECONTENT, 18 files) and fields in an attribute's extension dictionary (2 files): both
readers leave an ATTRIB's extension dictionary out. Test: `fields_roundtrip`.

### 3D

23 files hold 3D content; 9 of them hold modeler (ACIS) solids or regions:

| What | Files (DWG and DXF) | Entities |
|---|---|---|
| 3DSOLID | 5 | 31 (one assembly with ACSH history objects) |
| REGION | 11 | 79 |
| 3DFACE | 12 | 18,498 |
| Polyface and polygon meshes | 12 | about 9,000 polyfaces, mostly in AutoCAD LT laser files |

Every solid in the corpus stores its modeler data in the 2013-and-later data store
(`AcDb:AcDsPrototype_1b`), as binary (SAB); none as text (SAT). Without the `solids` feature the
reader keeps the bytes and writes them back; with it, the kernel translated every body it was
given but one solid of one assembly, and computed faces and volume.

Two files (one of 2018 with AutoCAD Mechanical linetypes, one assembly) hold 11 solids with no
isolines: AutoCAD writes their wireframe block without its point, and a flag before it says so.
The reader took the point as always there, so 6 of them failed ("BITLONG code 11 is unused",
"truncated") and the other 5 were kept with a wrong GUID. Read by that flag, every solid and region
of the 2013-and-later files decodes to its record's end, with the GUID of its DXF twin, and DraftCraft
writes its own solids that way. Test: `acis_data_store::a_solid_without_a_wireframe_point_keeps_its_guid`.

### What the corpus tells about ACIS

From the data store records, read as SAB headers and entity names (no proprietary program read;
these are the files' own bytes):

- Headers: `ACIS BinaryFile` with ASM versions 218.0.0.5116, 219.0.0.5600, 222.0.0.1700 (files of
  2015–2017), and `ASM BinaryFile4` with 223.0.1.1930, 230.1.0, 231.6.1, 231.6.2, 231.6.3
  (2025–2026). Product string "Autodesk AutoCAD".
- Topology records: body, lump, shell, face, loop, coedge, edge, vertex, point, transform.
- Geometry: plane-surface, cone-surface (also cylinders), straight-curve, ellipse-curve (also
  circles) in all 16 files with solids. 4 of them (2 drawings, each as DWG and DXF) also hold
  spline geometry: 184 spline-surfaces, nearly all procedural (`cyl_spl_sur` 176, `exact_spl_sur`
  8, `nurbs` 8), 388 intcurve-curves (`exact_int_cur`, `int_int_cur`, `par_int_cur`) with their
  pcurves, and `null_surface`/`nullbs` placeholders. A reader or exporter that handles only
  planes, cones and lines refuses these solids (the drawing-export plugin does: "face … is a
  spline surface").
- Attributes: DXID-attrib, rgb_color-st-attrib, persubent-acadSolidHistory-attrib, and the
  faceting attributes ptlist-eye-attrib, ref_vt-eye-attrib, fmesh-eye-attrib, eye_refinement,
  vertex_template.

So the BinaryFile4 header (ASM 223 and later) is what current AutoCAD writes, and a reader must
skip the eye-attributes (cached tessellation) and history attributes it does not model.

### R12 DWG

AutoCAD Release 11 and 12 (AC1009) save a DWG of their own layout, read now by
`crates/io/src/dwg_r12.rs`. It turns the file into the groups a DXF of the same drawing has and
gives them to the DXF reader, so an R12 DWG gets every rule the DXF reader has. What the reader
knows of the format comes from the corpus's 10 files and was checked against each record's CRC:

- A header with the version, where the entity section, the block entities and the tables are, and
  one descriptor per table (record size, count, offset): BLOCK, LAYER, STYLE, LTYPE, VIEW, and
  after the header variables VPORT, APPID and DIMSTYLE. Each table record and each entity
  ends with a CRC-16 (seed 0xC0C1).
- An entity is a type byte, a flag byte, its length, its layer's index and a word of options
  whose bits say which of its DXF groups follow, in DXF group order. The flags give its colour,
  linetype, elevation or 2D points, thickness, handle, extended data and whether attributes or
  vertices follow. Angles are radians; text is in the Windows code page 1252.

Read: layers (colour, linetype), linetypes (description and dashes), text styles, application
names, dimension style names, blocks, and LINE, POINT, CIRCLE, ARC, TRACE, SOLID, TEXT, ATTDEF,
ATTRIB, INSERT with its attributes, POLYLINE with its vertices and widths, and DIMENSION, with
their colour, linetype, thickness, handle and extended data. All 10 files read with nothing left
out (4 to 338 entities each, every title block, dimension and hatch block among them) and keep
every entity when saved as DWG 2018. The test drawing is written by the test
(`dwg_r12::tests`), with a damaged copy of it for every truncation and flipped byte.

Not read yet, and named in the note on opening if a file has them: SHAPE, 3DFACE, 3DLINE and
VIEWPORT entities, and entities with the flag 0x10 (paper space, it seems; the corpus has none). The header variables, the dimension style settings
and the VIEW, UCS and VPORT tables take DraftCraft's defaults: their offsets are known, their
fields are not mapped yet. Writing R12 DWG is not planned; such a drawing is saved as a current
DWG or as R12 DXF.

## Draw order

A SORTENTSTABLE gives a space's draw order (DRAWORDER). 438 files had at least one, and DraftCraft
read none of them from DWG (it did from DXF). They are read now: the space is put in the table's
order by the DXF reader's rule, and a 2013 LT drawing with a DXF twin now has the same order in
model space and both layouts. 4 of 194 tables in one sample also list entities the file no longer
has; they are ignored. The writer writes a SORTENTSTABLE it is given; DraftCraft's own drawings
keep draw order as entity order and need none. Test: `dwg_read_applies_the_draw_order_table`.

## Round trip

661 DWGs saved as DWG and reopened (`draftcraft-cli roundtrip`), with differences grouped:

| Difference | Files | Count | Now |
|---|---|---|---|
| A dimension's text middle point changes, and its stored measurement (−1, "not computed") is replaced by the computed one | 194 | 1,399 dimensions | Fixed: an unedited dimension keeps both |
| Anonymous blocks no INSERT uses (`*U`, `*D`, old dimension blocks) are dropped | 167 | 22,085 blocks, ~210,000 entities | Deliberate (#495): leftovers of deleted dimensions and blocks, which no program shows and AutoCAD drops too |
| Circles, arcs, polylines, solids and inserts in a side or tilted plane are written with extrusion +Z | some | | Fixed: written in their OCS with their extrusion |
| Title-block attributes on layer 0 move to the reference's layer | 130 | | Fixed |
| Aligned attribute definitions: the baseline start is recomputed from DraftCraft's fonts | some | | Fixed: the readers mark each justified text, attribute definition and reference with attributes with a fingerprint of what it held (`Foreign::texts_as_read`); while it holds the same, its stored baseline start is written as read (`an_unedited_justified_text_keeps_its_stored_baseline_start`) |
| LAYER linetype `CONTINUOUS` becomes `Continuous`; `$CMLSTYLE` `Standard` becomes `STANDARD` | many | | Fixed |
| `$STYLESHEET` lost; `$ISOLINES`, `$XCLIPFRAME`, the paper limits and about 80 other settings reset; `$TILEMODE` lost | many | | Fixed, `$CMATERIAL` too |
| A layout's paper units flag set to millimetres | some | | Not a change: units following a metric MEASUREMENT are millimetres; the comparison now says so |
| A table in a block gets text height 0, read back as 0.18 | some | | Fixed: its style's height |
| Annotative objects in blocks lose their scales | some | | Fixed |
| Dictionaries trimmed: plot-style names, AEC and ACAD_ASSOCNETWORK entries | some | | Plot style names fixed: every name of the file is kept in its order, also those nothing uses (`unused_plot_style_names_survive_dxf_and_dwg`). AEC and ACAD_ASSOCNETWORK entries are kept when their objects are: an entry holding an XRECORD survives DXF and DWG, and the trimmed ones hold AEC_* and ACDBASSOC* objects, which wait for goals 5 and 6 |
| Extension dictionaries of dimensions in layouts | some | | Fixed: a layout is an object, and both readers dropped its extension dictionary; it is kept now as a table record's is (`a_layouts_extension_dictionary_survives_dxf_and_dwg`). A paper space dimension's was kept already |
| Kept records that name an annotation scale (AutoCAD's scale lists of annotative objects, XRECORDs) have it replaced by the null handle: the scale list is rewritten under DraftCraft's keys (`S0`…) and AutoCAD's (`A0`…) no longer name a written scale | 272 | 1,500 records | Fixed: a scale is known by its name, not its key (`a_reference_to_an_annotation_scale_survives_dxf_and_dwg`) |
| The header's DIM* variables that differ from the current style (AutoCAD's style overrides) are replaced by the style's values, so new dimensions drawn in AutoCAD after the save change size (text 0.18 → 10, arrows 0.18 → 5) | up to 90 | | Fixed: the header gets the style with the overrides, which is also what DraftCraft draws new dimensions with; editing the style clears the overrides as before (`the_headers_dimension_overrides_survive_dxf_and_dwg`) |
| Header variables the DXF writer had no entry for are lost when a DWG is saved as DXF: `$DIMASO`, `$DIMSHO`, `$DIMSAH`, `$DIMUPT`, `$DIMALTTD`, `$DIMALTTZ`, `$DIMTXTDIRECTION`, `$DIM(ALT)MZF/MZS`, `$LIMCHECK`, `$PLIMCHECK`, `$PELLIPSE`, `$SKPOLY`, `$TEXTQLTY`, `$OLESTARTUP`, `$TSTACKALIGN`, `$TSTACKSIZE`, `$PINSBASE`, paper space's UCS and both spaces' orthographic UCS origins | 661 (DWG → DXF), 193 (DXF → DXF) | | Fixed: kept and written as read; a UCS name only when the drawing has that UCS (`more_header_settings_survive_dxf_and_dwg`). `$DIMLTYPE`/`$DIMLTEX1`/`$DIMLTEX2` are written by name as AutoCAD writes them, only a linetype the drawing has, and reach the DWG header (46 DWGs named the ByBlock linetype and lost it; `the_headers_dimension_linetypes_survive_dxf_and_dwg`). Still not kept: the paper extents (computed), `$LASTSAVEDBY`, `$INTERFEREOBJVS`/`$INTERFEREVPVS` (handles), and the drawing properties (`$AUTHOR`, `$KEYWORDS`… in 2 DXFs) |
| IMAGEDEF_REACTOR not written | 41 objects | | Fixed: its DXF 330 (the image) is the DWG record's owner, and the encoder refused the extra group (`an_images_definition_reactor_is_written_in_dwg`) |

Not defects, though the comparison lists them:

- **A block's VIEWPORT whose clip entity isn't in the file** (32 files): the viewport names a
  handle that no object of the file has. It is written without the clip, which is what the
  reference means.
- **XRECORDs naming entities that aren't there** (309 in 118 files): AutoCAD's ASE block hierarchy
  index (`ASEBlockHierarchyIndexRecord`) and tables' round-trip records list entities that were
  deleted or sat in anonymous blocks nothing uses; those references are written null. The ones
  naming a table's content wait for goal 6.
- **Objects lost DWG → DWG** (71 files: DICTIONARY 516, FIELD 108, XRECORD 76,
  BLOCKPARAMDEPENDENCYBODY 13, ACAD_EVALUATION_GRAPH 6): the sampled ones are owned by objects
  DraftCraft doesn't read yet (AutoCAD Architecture's, table cells', the associative network's), and
  go with goals 5 and 6.

DXF saved as DWG lost VISUALSTYLE in 45 files (864 visual styles), all 2010 DXFs from a program
other than AutoCAD that keeps the colour 62 (5) of the layout before 2010 ahead of the edge colour
(63): the regrouping for the DWG's version refused them. That group is now left out and the
rest is AutoCAD's 2010 layout (`a_2010_visual_style_with_the_older_colour_group_goes_through_dwg`).
Still lost DXF → DWG: proxy objects (7 R14 DXFs, 168 objects), MENTALRAYRENDERSETTINGS (14), and
in 14 files the data store (ACDSDATA).

## Confirmed by this corpus

- **A hatch's elliptic edge stores ellipse parameters in DWG**: in all 27 loops with one, reading
  start and end as parameters closes the loop exactly; reading them as angles leaves gaps up to
  0.009. No DXF in the corpus has such an edge, so the DXF half stays open.
- **Draw order**: AutoCAD's SORTENTSTABLE fields as the ODA specification gives them (count, sort
  handles in the data stream, block record and entities among the references).
- Every container version from R13 to 2018 opens, from every program in the table above.

## Not confirmed yet, though the corpus has the type

These need an AutoCAD DWG with its exact same-version AutoCAD DXF, which this corpus lacks for
them:

- LEADER annotation height and width from 2010 on (56 AutoCAD-saved files with leaders, 2013 and
  2018).
- The order of a diameter dimension's points 15 and 10 (74 files).
- OLE2FRAME's fields (32 files).
- A multiline style element's linetype before 2018: no file has one.

## Priorities

By the files each would help:

1. Draw order (done) and orphan entities (done).
2. MATERIAL with any property, and the layer's material: 145 files (done).
3. The round trip's changed dimension text, tilted entities, attributes, settings and names
   (done; the dropped anonymous blocks are deliberate).
4. RAPIDRTRENDERSETTINGS, SUN, PLOTSETTINGS kept and written: 142 files (done).
5. FIELD and FIELDLIST: 110 files (done).
6. Name case kept (`CONTINUOUS`, `Standard`) and `$STYLESHEET` (done); `$CMATERIAL` with materials (done).
7. The 3DSOLID records that fail to decode (done).
8. A reader for R12 DWG: 10 files, a format of its own (done).
9. Associative arrays and the constraints' network (ACDBASSOC*): 123 files, waiting for AutoCAD's
   DXF of such drawings; then tables' content (51), MText attribute context data (41), proxy
   objects (39) and AutoCAD Architecture's objects (31).
