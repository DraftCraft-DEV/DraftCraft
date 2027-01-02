# DraftCraft changelog

What changed in each release, for the people who use DraftCraft. The app shows the new sections in
its What's New window at the first start after an update (and from Help › What's New), so this file
is built into every release: nothing is downloaded to show it.

How to write it (see AGENTS.md):
- Every user-visible change adds a line under `## Unreleased`, in plain words for users.
- One `- ` line per change; `### ` headings group them. Lines are not wrapped.
- Before a release, `cargo xtask version set X.Y.Z` moves the `## Unreleased` lines into `## X.Y.Z`.

## Unreleased

### New
- Open CorelDRAW drawings (.cdr, versions 1 to 27) and CorelDRAW exchange files (.cmx): each page is placed side by side, layers keep their names, outlines come in as polylines, exact splines, circles and ellipses in their colours, and text as multiline text. Fills, bitmaps and guidelines are not read yet, and a note says what was left out.

### Improved
- The maker's name now reads Design Engineering Ventures {D.E.V.}, the new name of DraftCraft Engineering Ventures.
- New installs go into a DEV folder: `Programs\DEV\DraftCraft` for one account, `Program Files\DEV\DraftCraft` for everyone. A copy in the old default folder (`DraftCraft\DraftCraft`) moves there at its next update, and the old folder is removed when it is empty; a folder you chose stays where it is. After the move, pin DraftCraft to the taskbar again: a pin made before it points at the old folder.
- TRIM shows what a click would do before you click: the piece it would take away fades, and the rest of the object stays as it is. EXTEND shows the object as it would become.
- The ViewCube's corners and edges light up on every face they lie on and are easier to hit: they are larger, and the ones at the cube's outline take the pointer a little outside it too.

### Fixed
- A new layer's name is selected when it opens for typing, so what you type replaces it: `DIM` no longer becomes `Layer1DIM`.
- Splines and conics move along Z, with the 3D gizmo and with 3DMOVE, instead of going back to where they were. They keep their height when edited, and DWG and DXF files keep it.
- EXTRUDE, REVOLVE, SWEEP, LOFT and PRESSPULL take closed splines and whole ellipses, with true curved faces.

## 3.7.0

### Improved
- 3D solids are built on solidcore's version of 25 December 2026, the one SolidCraft's current builds use. A few fillets, shells and moved faces that were refused now work.
- UNION of many solids takes less time, and so does opening a drawing with a solid of many separate pieces: they are joined all at once, not one after another.
- FILLETEDGE and CHAMFEREDGE say so when the edge you picked has no corner to round, because its faces run on smoothly across it.

### Fixed
- STEP: solids with a face too thin for the file's own accuracy open. DraftCraft refused them with "the healer changed the record's topology", and could not open its own STEP copy of some others.
- FILLETEDGE, CHAMFEREDGE, SOLIDEDIT Shell and PRESSPULL on a solid of several pieces (a UNION of solids that only touch at a corner or along a line, or lie apart) change the piece you pick and leave the others as they are. Before, a piece could disappear or turn inside out without any message.
- SUBTRACT, UNION and INTERSECT with a solid of several pieces that touch use every piece. Before, SUBTRACT could leave out one of them without any message, and some of these were refused.
- FILLETEDGE and CHAMFEREDGE take the rim of a cylinder or cone wherever you pick it. At one point of the rim, its 0° point, they refused it.

## 3.6.1

### Fixed
- NC1: the round end of a slot or plate is no longer drawn as a straight line when the file gives its radius a little too small (by up to 0.025 mm).

## 3.6.0

### New
- Parts: MAKEPART (Insert ▸ Part) makes a part of drawn objects, with a mark, material, grade, thickness and quantity. A part is a block, so every copy follows when it changes, and it stays a part in DWG and DXF files.
- Explode a part, edit it, and MAKEPART gives the part its new shape, wherever the exploded copy lies and however it is turned or mirrored, or makes a new part of it under another mark.
- MAKEPART closes an outline drawn as separate lines and arcs when their ends meet. When there is a gap it says so, and NC1OUT refuses the part instead of writing a hole as the plate.
- PARTDATA, and a new Part section in the Properties palette, show and change the data of one part or many at once: mark, material, grade, thickness, grain, whether nesting may rotate or mirror it, priority, order, drawing, phase, revision, profile and quantity.
- NC1IN (Insert ▸ Import ▸ NC1 Parts) brings in many NC1 files at once, laid out in a grid, and lists the ones it couldn't read.
- NC1OUT writes an NC1 file for each part you choose, or for all of them, with the quantities of their copies added up. An unchanged part is written exactly as the file it came from; an edited plate is written from its geometry.
- Export Plain Geometry (File menu, or EXPORT with `plain`) writes a DXF or DWG with every block exploded and no part data, for a machine or a customer.
- Solid body files (.smb), the exact form of the solidcore kernel that DraftCraft and SolidCraft build on, open and import as 3D solids, and SMBOUT (File › Export Solid Bodies, or the Output tab) writes the selected solids, or all of them, one file for each. Nothing is approximated, and a part keeps its true size whatever the drawing's unit.

### Improved
- NC1 files open and import as parts, with each kind of path on its own layer: CUT-EXTERNAL, CUT-INTERNAL, ETCH, PUNCH and TEXT. Scribed lines, punch marks and marking texts are now drawn. Plates open flat, ready to edit; beams, channels, angles and tubes keep their 3D solid.
- An NC1 part can be edited and saved as NC1 again; before, only an unedited one could.
- When two drawings have different parts of the same name, pasting, importing or inserting numbers the second one instead of using the first one's shape.
- PURGE says when a block it removes was a part.
- ACISOUT also writes the 3D solids inside blocks, each where the block is placed.

### Fixed
- EXPLODE keeps the height a block reference is placed at, and its Z scale: the objects no longer drop to height 0, and a 3D solid keeps its proportions.
- NC1: the round ends of slots, and round plates and openings made of two arcs, are true half circles. When the file had rounded their radius up they came out too shallow, by up to 0.9 mm.

## 3.5.0

### New
- INSERT asks for a block's attribute values all at once in the Edit Attributes dialog: OK places the block straight away with the values shown, which you can change later. Values typed at the command line still work, scripts and LISP routines are still asked at the command line, and ATTDIA 0 asks there every time.
- A Browse button at the top of the Blocks palette chooses a DWG or DXF drawing: Libraries shows it, first the whole drawing and then the blocks in it, and Recent remembers it. With FILEDIA 0, or where there is no file dialog, you type the drawing's path instead.
- Typing ~ at -INSERT's block name prompt opens the file dialog to choose a drawing to insert.
- A layout can now plot its extents, the display or a window, not only the whole sheet: choose the plot area in the Page Setup Manager or the Plot dialog, and pick a window with "Window <" in paper space.
- "Center the plot" now works for layouts, for every plot area but Layout, as in AutoCAD, so a window plotted to PDF lands in the middle of the paper without placing it by hand.
- The X and Y plot offsets now work for layouts, for every plot area as in AutoCAD, and are saved with the drawing: they place the plot when it is not centred, and they move the sheet of a Layout plot area, which is never centred.
- Dimension styles have a Units preset on the Primary Units and Alternate Units tabs: one pick sets the format, precision, zero suppression, unit mark and scale factor, such as Architectural 1/16", Fractional inches with the inch mark, Decimal inches, Feet and decimal inches, Millimeters 0.0 mm, Centimeters, Meters or Architectural from a millimeter drawing, each shown with a sample.
- The Units preset says when its scale factor converts the drawing's units, for example inches to millimeters (× 25.4), in its list and under it. In a drawing whose units are not set (INSUNITS 0), presets show lengths as drawn instead of converting them from inches.
- A Show units choice in the Dimension Style dialog puts mm, cm, m, in, ", ft or ' after the measurement, never a second mark on Architectural or Engineering dimensions, and offers to convert the numbers when they are in another unit.
- The Dimension Style dialog now sets angular units (format, precision and zero suppression), the alternate units' precision and prefix or suffix, the tolerance method (None, Symmetrical, Deviation, Limits or Basic) with its precision and zero suppression, the text's horizontal position and alignment (Always horizontal, Along the dimension line, or ISO: along it inside the extension lines and horizontal outside), what moving the text does, and a dimension line between the extension lines.
- The Dimension Style dialog draws a live preview of a linear, an angular and a radius dimension with the real dimension renderer, in the style's font, fractions and colours, below every tab.
- A "..." button beside Text style in the Dimension Style dialog opens the Text Style dialog and comes back to the dimension style afterwards; a note says when the chosen text style's fixed height is used instead of the text height.
- Options › Drafting has "Snaps skip hatches" and "Snaps skip dimension extension lines" (OSOPTIONS), to choose whether object snaps skip them.
- The Properties palette shows the text style, unit format, precision, fraction format, unit shown and tolerance method of the selected dimensions, also of several at once (*VARIES* where they differ), and changes them as each dimension's own style overrides, which AutoCAD and other programs read from DWG and DXF.
- Scripts and AI apps can set dimension styles with `unitsPreset` and `altUnitsPreset`, and dimensions with `textStyle`, `unitFormat`, `fractionFormat`, `unitMark` and `toleranceMethod` in `properties.set`.
- Ribbon panels tear off: drag a panel's title off the ribbon and it floats, with its tools rearranged to fit the window. Drop it at the left, right or bottom edge of the drawing to dock it there, or on another torn-off panel to join them. Each panel's arrow, or Window › Return Ribbon Panels to Ribbon, puts them back.
- The application bar (the application button, Quick Access Toolbar, workspace list, search box and title) can be hidden with Window › Application Bar or View › Interface › Application Bar, in 2D Drafting, Classic and 3D Modeling, and each workspace keeps your choice. While it is hidden, the window's title bar shows the title, the menu bar shows and its File menu holds the Application Menu's items, and Tools › Search opens the search box. Tools › Workspaces now lists the workspaces at its top.
- The Text Editor tab has a Style panel: pick the text style, make the text annotative, set its height from a list of common heights or type one, and give it a background mask.
- The text editor's font lists offer the fonts installed on your computer and the shape fonts (such as romans.shx) as well as the common families.
- The Text Editor tab's Justification list sets where multiline text is attached (the nine points from Top Left to Bottom Right), and Line Spacing (1.0x to 2.5x) sets the line spacing of the selected paragraphs; Clear Paragraph Spacing takes it away again.
- Paragraphs of multiline text can be distributed (every line spread to the full width), and lists can be lettered (a. b. c. or A. B. C.); Bullets and Numbering › Off takes a list away.
- The new Paragraph dialog sets a paragraph's tab stops, first-line, hanging and right indents, alignment, space before and after, and line spacing.
- Multiline text can be set in columns from the Text Editor tab: no columns, dynamic or static columns, a column break, and Column Settings for their number, height and gutter.
- The Background Mask dialog puts a mask behind multiline text, filled with a colour or the drawing's background, with its border offset.
- The Symbol list offers the full set of drafting symbols (among them angle, delta, centre line, property line, boundary line, squared and cubed, and the non-breaking space), and Other… inserts any character from a table or by its code.
- TWEEN (also TWEENCURVES, Home › Draw next to Spline) draws curves evenly spaced between two curves: lines, arcs, circles, polylines, ellipses and splines, both open or both closed. Choose how many, and whether to match the curves by parameter or by length; two polylines of straight segments with the same number of vertices give polylines.
- JUSTIFYTEXT (Modify > Object > Text > Justify, or Justify on the Annotate tab's Text panel) changes the justification of single-line text, multiline text and attributes without moving them on the drawing.
- SCALETEXT (Modify > Object > Text > Scale, or Scale on the Annotate tab's Text panel) changes the height of single-line text, multiline text and attributes, each about its own base point: to a height you type, to another text's height, or by a scale factor.

### Improved
- Extra data that add-ons and other programs store on an object (XRECORDs) now goes with the object when it is copied, mirrored, arrayed, exploded or pasted, and is saved in DXF and DWG.
- A steel part opened from an NC1 file keeps its part data, also when saved as DWG or DXF, and Save As offers NC1 to write the part back as it was read.
- ATTREQ and ATTDIA are kept between sessions and are the same in every drawing: set ATTREQ to 0 once to insert blocks without being asked for attribute values, or ATTDIA to 0 to be asked at the command line.
- A click in the drawing while INSERT asks for an attribute value no longer takes the default value: press Enter for that.
- INSERT of a block with two attribute definitions that share a tag asks for each value once and gives each its own value, at the command line and in the Edit Attributes dialog, instead of asking for ever.
- Before its options were ever changed, the Blocks palette started INSERT with a scale of 0, which INSERT refused; it now starts at scale 1, with the point, scale and rotation specified in the drawing.
- A window plot shows only what lies inside the window, in the PDF, the PNG and the plot preview alike, even where the window leaves paper to spare beside it.
- A layout plotting its Layout area now plots at the scale in the Plot dialog or its page setup, as AutoCAD does: at 1:2 the sheet plots at half its size from the corner of the printable area, in the PDF, the PNG and the preview, instead of at 1:1 whatever the Scale field said.
- The Dimension Style dialog's tabs always show their scrollbar and are taller, so the settings below the first screen, such as the angular units on Primary Units, are easy to find.
- Stacked fractions and tolerances leave a little room before and after them, so the R, the digits, the inch mark or ± beside them no longer touch the fraction.
- Precision lists in the Dimension Style dialog read in the chosen format: 0'-0 1/16", 0'-0.00", 0 1/16 or 0.00.
- The Properties palette shows Style and Justify for single-line and multiline text, and Obliquing for single-line text, also when several texts of one type are selected (*VARIES* where they differ); Justify keeps the point the text is placed by, as in AutoCAD.

### Fixed
- Blocks, drawing files, external references, imported DWG and DXF files and objects pasted from another drawing now keep their true size in a drawing of another unit, as in AutoCAD: a millimeter part placed in an inch drawing no longer comes in 25.4 times too big. Blocks already in a drawing keep the scale they have; no longer type a scale of 25.4 or 1/25.4 to make up for the units.
- Importing STEP, ACIS and NC1 files, exporting NC1 plates, attaching PDFs and geographic locations now know every drawing unit, US survey feet and microns among them, so sizes no longer come out wrong in those drawings.
- More of the Dimension Style Manager shows in your interface language: its zero suppression, tolerance value, text style, text placement and justification labels.
- Making paragraphs a bulleted, numbered or lettered list in the text editor no longer takes away their alignment, space before and after, or line spacing.
- Multiline text now lays out a paragraph's own line spacing (as AutoCAD writes it) instead of the whole text's.
- In the text editor's colour list, ByLayer now writes a ByLayer colour, so the text takes its layer's colour; ByBlock is added, and Object color takes away a run's own colour. Thanks to jayzed80, whose CADCraft fixes these follow.
- Multiline text whose colour is set to ByLayer or ByBlock inside the text is now drawn in the layer's or the block's colour instead of the object's.
- In the multiline text editor, a paragraph after one with an alignment, tab stops, a right indent or space before and after no longer takes them on when the text is saved.
- Multiline text set in columns is no longer turned slightly when saved as a DWG of AutoCAD 2013 or earlier.

## 3.4.2

### New
- The Text Style dialog (STYLE) can now change a style's font: it lists DraftCraft's stroke font, the TrueType and SHX fonts found on your computer and the fonts the drawing uses, with a box to search the list. Text and dimensions that use the style, through their dimension style or their own override, are drawn again in the font you pick.
- The Dimension Style Manager's Primary Units tab has a fraction height scale (DIMTFAC) beside the fraction format for architectural and fractional units.

### Fixed
- Object snaps no longer find points on dimension extension lines, as in AutoCAD: aiming at a corner that a dimension measures now snaps to the corner, not to the start of the extension line just beside it. The centre mark of a radius or diameter dimension still snaps. Node also snaps to the middle of a dimension's text.
- Stacked fractions in architectural and fractional dimensions no longer touch or cross the dimension line, and the gap in the dimension line around them is as wide as the fraction.
- The fraction height scale (DIMTFAC) now sets the size of stacked fractions in architectural and fractional dimensions, as it already did for tolerances.
- Architectural and engineering dimensions no longer show a doubled inch or foot mark, such as 5'-6 1/2"", when the dimension style's suffix (DIMPOST) adds one, for example after a style changes from fractional to architectural units. The Dimension Style Manager says so under the suffix.
- Dimensions with stacked fractions or tolerances keep them when the drawing is saved as DWG or DXF, so they look the same when the drawing is opened again and in other programs.
- The zero suppression boxes in the Dimension Style Manager (Primary Units and Alternate Units) now set the leading, trailing, zero feet and zero inches options they show; before, each box changed a different option. Only the boxes that apply to the chosen unit format can be ticked.
- The Dimension Style Manager's text placement list now offers Below, and JIS sets JIS placement instead of putting the text below the line.
- For architectural and engineering units, the Dimension Style Manager no longer offers an inch or foot unit suffix, which those units show already.
- The choices in the Dimension Style Manager's lists, and the field names in the Text Style, Table Style and Multileader Style dialogs, now show in your interface language.
- A DWG file made with a plug-in DraftCraft doesn't have, such as a piping drawing from a plant-design application, no longer opens with an empty model space: the plug-in's objects (proxy objects) are drawn from the picture they saved of themselves, in plan and in 3D views, as AutoCAD draws them, and saving keeps them unchanged in DWG and DXF files.
- Objects made by other applications are selected as one object and can be erased when their application allows it; Move, Rotate, Scale, Copy, Block, Array, Write Block and the clipboard leave them as they are, and their colour, layer, linetype and other properties change only when their application allows it.
- The PROXYSHOW system variable says how objects made by other applications are shown: 0 hides them, 1 draws their pictures (the default), 2 draws a box around each.

## 3.4.1

### Fixed
- Window › Reset Palettes now puts back only the palettes and panels: your recent and pinned drawings, your Connect AI, system cursor and Start page settings and your other preferences stay as they were.
- Two different PDF files or images with the same name, attached with no path, no longer show the same file: the second one is saved with its whole path, so each shows its own file. A drawing also no longer shows another open drawing's file of the same name.
- A PDF that can't be attached (a page it doesn't have, or a file that isn't a PDF) no longer changes what an underlay of the same name already in the drawing shows.
- With "Specify on screen" in the Attach Image or Attach PDF Underlay dialog, a file that is missing or can't be read now keeps the dialog open and says why, instead of closing it and leaving you at the command line.
- The Attach Image dialog's preview now finds a file named relative to the drawing's folder, as attaching it does, instead of saying "File not found.".
- An AutoLISP routine that changes an object with entmod no longer removes the object's extended data (xdata) from other applications.
- Saving a drawing as DWG keeps the spelling of built-in names the file used, such as CONTINUOUS and STANDARD in older files, instead of changing them to Continuous or Standard.
- A viewport inside a block keeps the shape that clips it when the drawing is saved.
- A block attribute set to ByLayer stays ByLayer, and on its block reference's layer, when the drawing is saved, instead of taking the colour or layer of the block's attribute definition.
- Dimensions in drawings from older AutoCAD versions keep the geometry they were drawn with when the drawing is saved, and show their measurement.
- A wipeout saved as DWG keeps the corners it had, instead of gaining a copy of its first corner.
- Ellipses, leaders and multiline text drawn with their normal pointing down keep it when the drawing is saved, instead of being turned to face up.
- 3D solids made of cylinders joined at an angle open instead of being left out.
- 3D solids in drawings in inches open where AutoCAD shows them, not 25.4 times as far from the origin.
- 3D solids in a small DWG file that used to be a large drawing open instead of being left out.
- 3D solids that touch themselves along a line, such as a round bar united with a plate it lies on, open instead of being left out.
- Some small DWG files that DraftCraft refused with "back reference 7 bytes behind output of 0 bytes" now open.
- Lofted 3D solids whose end circles are split in two open instead of being left out.
- In a 3D view, blocks and dimensions on a wall or another tilted plane stand there instead of lying on the floor.
- Small round 3D solids far from the origin, as in a drawing in site coordinates, open instead of being left out.
- In a shaded 3D view, what is behind a solid no longer shows through it. While you orbit, pan or zoom, the faces are drawn with fewer pixels on a high-resolution screen and sharpen as soon as the view stops.
- The 3D view leaves out 3D solids that are hidden or on a layer that is off or frozen, and solids in blocks keep their colour instead of showing in white.
- Zoom In, Zoom Out, a zoom factor and Zoom All work in a 3D view, and Zoom Extents there frames what shows, where it stands.
- Shift and the middle mouse button orbit from the plan view too, not only once the view is 3D.

## 3.4.0

### New
- The Attach Image and Attach PDF Underlay dialogs now let you choose how the file's path is saved with the drawing: the full path, a path relative to the drawing's folder (so the drawing still finds the file when you move the whole project folder), or no path (the file is looked for next to the drawing).
- "Specify on screen" in the Attach Image and Attach PDF Underlay dialogs: turn off Fit to view and pick the insertion point, the size and the rotation in the drawing after OK, each one on its own; the dialog fills in the rest.
- The Attach PDF Underlay dialog shows the file's pages as thumbnails: click one to choose that page.
- -IMAGEATTACH and -PDFATTACH at the command line, and IMAGEATTACH and PDFATTACH in scripts, ask for the file, the path type, the page of a PDF, the insertion point, the size and the rotation; Esc before the last answer attaches nothing, and Undo takes the whole attachment back in one step.
- Classic toolbars have flyouts: a button with a small triangle in its corner holds related tools, such as Circle's eight ways of drawing a circle, Rectangle and Polygon, Ellipse and Elliptical Arc, or Trim and Extend. Click the triangle, or press and hold the button, to open the list; the tool you pick runs and the button shows it from then on, also after DraftCraft restarts. A flyout offers the same tools as the ribbon's button for that tool.
- In Customize User Interface you can add a flyout to a toolbar, remove it, or turn on Use Own Button so it always shows its first tool.
- In Customize User Interface you can choose how each ribbon button with a drop-down list behaves: Split Follow shows the tool you last picked, Split always shows its own tool, and Drop Down opens the list wherever you click it. Reset to Default brings a button's usual behaviour back.
- Clear Remembered Picks in Customize User Interface makes every ribbon button and toolbar flyout show its own tool again.

### Improved
- A file the Attach Image or Attach PDF Underlay dialog can't attach keeps the dialog open and says why, so you can choose another; Esc closes the dialogs.

### Fixed
- The page preview in the Attach PDF Underlay dialog now shows the page you choose, not always the first one you looked at.

## 3.3.2

### Improved
- Double-click a ribbon tab, or the empty part of the tab row, to collapse the ribbon to its tabs, and double-click again to bring it back; a single click on a tab now only selects it.
- A ribbon button with a drop-down list, such as Circle, Arc, Rectangle, Trim, Fillet or Array, now shows the tool you last picked from its list, and clicking the button runs that tool again; each button keeps its pick when DraftCraft restarts. Dimension, Measure and Visual Styles still show and run their own command.
- The box that opens when you double-click a text or an attribute definition now covers the text as drawn, whatever its justification, and opens with all of its text selected, so typing replaces it.
- A click on the drawing outside the text box now keeps what you typed, as Enter does; Esc still cancels.
- Closing the text box with the text unchanged no longer changes the object or adds an undo step, so a dimension from a DWG or DXF file keeps the look it was saved with.
- Text too long for the text box is now asked for at the command line instead of being opened cut short.
- The text box of annotative text and dimensions is now the size the text is drawn at the current annotation scale.
- Undo in a newly opened text box no longer brings back what was typed in the last one, and text typed for one object never shows up in another drawing's box.

### Fixed
- The grid and the command line now stay visible after you orbit into a 3D view: the grid lies on the current UCS, behind your model, follows the snap base, snap angle and isometric grid, and turns on and off with F7 as in the plan view.
- Double-clicking a dimension now opens its text for editing, in a box over the text as drawn: `<>` stands for the measured value, which is shown under the box, and emptying the box gives the dimension its measured value back.

### New
- Workspace modes: the workspace list on the Quick Access Toolbar and the status bar now offers 2D Drafting (the ribbon, as before, and still the default), Classic (a menu bar in the style of the early-2000s AutoCAD layout with docked toolbars: Standard and Layers and Properties across the top, Draw and Object Snap down the left, Modify and a palette launcher down the right beside the Properties palette, every button with a tooltip giving its name, what it does and its command, a command window docked at the bottom with three lines of history, in a pitch-black look with a white grid), 3D Modeling, and Command Line (only the drawing, the command line and the status bar: no menus, toolbars, file tabs, ViewCube or navigation bar, and choosing it in the interface asks you to confirm first, telling you how to get back). "Make This My Default" starts DraftCraft in the chosen mode, WORKSPACE (or WSCURRENT) typed at the command line switches by name or by the start of a name, and never asks, and a saved workspace remembers the mode it came from.
- Saved workspaces, the Quick Access Toolbar, hidden ribbon tabs and customized toolbars are now kept when DraftCraft restarts, and it reopens in the workspace you left when that is your default.
- New icons tell apart the variants that shared one: Elliptical Arc, Spline CV, Helix, Centerline, Polygonal and Freehand Revision Cloud, Copy Nested Objects, Break at Point, Edit Polyline and Edit Spline, and the From, Temporary Track and None snap overrides; the Extension, Parallel and Geometric Center snap markers are drawn on their own.
- Every workspace mode has its own colours, each one changeable in Options ▸ Colors (title bar, ribbon and toolbars, panels, tabs, text, accent, model and paper backgrounds, grid lines, crosshair, selection) with Reset to Default, and two colour presets for Classic; the Classic toolbars can be shown, hidden, docked left, right or top and filled with your own commands in Customize User Interface. A new Black interface theme comes with them.

## 3.3.1

### New
- The Start page shows a preview of each recent drawing, as cards or as a list with the date and size; pinned drawings stay at the top.
- Right-click a recent drawing on the Start page, or click its "⋯" button, to open it, open it read-only, pin it, copy its full path, show it in Finder or Explorer, see its properties, or remove it from the list. A drawing that was moved or deleted says so.
- A drawing opened read-only is never saved over its file: Save asks for a new name, and the tab and title bar say "Read-only".

### Improved
- Drafting Settings has tabs: Snap and Grid, Polar Tracking, Object Snap and Dynamic Input, with switches, and each object snap mode shows the symbol it is marked with; Select All and Clear All set every mode at once.
- Connect AI and the "Save changes?" box have a clearer layout, and the "Save changes?" box is fully translated.
- Every window has a darker title bar, rounder corners and a soft shadow, and buttons, fields and menus are a little roomier.

## 3.3.0

### New
- Connect AI (MCP), in the Tools menu and on the Add-ins tab: one switch lets AI apps such as Claude, ChatGPT and Cursor draw and edit in DraftCraft, with no command-line options, and one click adds DraftCraft to Claude Desktop, Cursor or Codex, or copies the setup for Claude Code and other apps. The AI app opens DraftCraft when it needs it, on macOS, Windows and Linux.

### Fixed
- SWEEP along a path with sharp corners (a polyline or 3D polyline with corners) makes the solid, mitered at each corner, instead of failing.
- A ball cut by two or more flat faces (a sphere intersected with a box, for example) opens again from DWG and DXF files, and is saved without its seam so it reads back whatever side the cuts are on.
- Solids with round edges that are not plain cylinders, such as a tapered extrusion, an extruded arc, a partial revolve, a filleted box or a sweep round a corner, open in AutoCAD again from DWG and DXF files saved by DraftCraft, instead of being dropped as damaged.
- DWG 2007 files with many objects open in AutoCAD without errors or recovery: AutoCAD looked for some objects in the wrong storage page, which in 3D drawings could lose every solid.
- DXF 2000 files saved from a drawing that came from a newer AutoCAD open in AutoCAD again, instead of being refused with an error in the drawing header.
- 3DSCALE, SCALE, MOVE and the other transforms refuse to make a solid larger than 10,000,000 or smaller than 0.000001 units, which couldn't be saved exactly, instead of making one that came back from the file as a mesh.

## 3.2.1

### Improved
- DraftCraft now names DraftCraft Engineering Ventures as its maker in its installers, packages and About window, with SkryxDev and WithShalom Studios credited as its founders; your settings carry over.

## 3.2.0

### New
- Multiline text keeps its background mask from DXF and DWG files and draws it: the text sits on a filled box, in its own colour or the drawing background's, that covers what is behind it, and the box is saved again in DXF and DWG.
- Text and attribute definitions have their own Backwards and Upside down, as in AutoCAD: new text takes them from its text style, changing the style later leaves existing text as it is, and the Properties palette shows and sets them. Text read from DXF and DWG files with its own flags is drawn mirrored as saved.
- New drawings can be in meters or feet, for construction and civil work: the Start page, Options and NEW offer them beside millimeters, centimeters and inches, with text, dimensions, hatches and linetypes sized to plot at 1:100 in meters and at 1" = 20' in feet.
- DWG files from AutoCAD Release 11 and 12 open, with their layers, linetypes, text styles, blocks, lines, arcs, circles, text, attributes, polylines, solids, block references, dimensions and extended data; their drawing settings take DraftCraft's defaults, and the note on opening names anything left out.

### Improved
- Drawings are saved as DWG by default, also for those updating from an earlier version; Options ▸ Open and Save or File ▸ Default Save Format switches back to DXF, and that choice is kept.

### Fixed
- DWG files from AutoCAD Release 11 and 12 open with their linetypes' real dash patterns; every linetype read with twelve wrong dashes before.
- Page setups are kept when a DWG is saved at another DWG version, for example a 2000 drawing saved as 2018.
- Fields are kept intact when a 2007 or later drawing is saved as a 2000 or 2004 DWG, and a DWG no longer lists fields it doesn't hold.
- A material's self-illumination is kept when a DWG is saved again.
- After renaming a text style or a block, a saved drawing no longer names the old one as its dimension text style or arrowhead, and the separate-arrowheads setting follows the current dimension style.
- Justified text is placed again when its text style's font changes, not left where the old font put it.
- Save As from the warning that a DWG save would leave things out now suggests DXF, which keeps them.
- Tool Palettes, QuickCalc, DesignCenter, the Sheet Set Manager and Help open beside the ViewCube and the navigation bar instead of on top of them, so the ViewCube no longer seems to vanish when one of them opens; a palette left over the ViewCube is moved aside when it is opened again.
- Each layout keeps its own UCS when a DWG is opened, and a saved drawing's paper space UCS is the current layout's, so AutoCAD no longer opens a layout in a UCS it was changed from; an orthographic UCS (Top, Front…) is no longer named after the UCS was turned away from it.
- Save As no longer seems to do nothing for STEP, ACIS or NC1: it offers STEP and ACIS only for drawings with 3D solids, no longer lists other commands' file types, and says in a message why a chosen type can't be saved.
- Some STEP files with curved spline faces open again instead of being refused with "unordered knots".
- HATCH by picking an internal point keeps the arcs of its boundary: a hatch in a circle is two half circles, not 100 short lines, so AREA and the pattern origin are exact. BOUNDARY keeps the arcs too, and an associative hatch keeps them when its objects move.
- One hatch picked both inside a shape and around it fills both, and AREA on a hatch measures what is filled, also where an island touches the outer boundary.
- SPLINE leaves out a second click on the same point, so the spline gets no kink there, and the preview no longer shows one with the cursor on the last point.
- SPLINEDIT on a closed spline drawn through fit points: moving its first control point moves the closing point with it, and deleting a control point keeps the spline closed.
- Splines with sharp corners (a knot repeated as many times as the degree, as in a rectangle drawn as one spline) are drawn with their corners sharp, no longer cut off or rounded.
- DWG files open with their draw order: objects sent to the back or brought to the front with DRAWORDER are drawn in that order, as they already were from DXF.
- DXF files whose lines end with a carriage return alone, as some programs write them, open instead of failing with "bad group code".
- The note on what a DWG file left out no longer counts objects left over from deleted blocks and polylines, which no program shows, as something saving would lose.
- Circles, arcs, polylines, solids and block references drawn in a side or tilted plane keep that plane when the drawing is saved as DXF or DWG, instead of being laid flat in the XY plane.
- Dimensions not changed since the file was opened keep their text position and measured value when saved again.
- Settings DraftCraft doesn't use itself, such as ISOLINES, the plot style table, XCLIPFRAME and the paper limits, are saved back as the file had them instead of being reset.
- A drawing saved while a layout is shown opens in other programs on that layout, as AutoCAD saves it.
- An attribute on layer 0 in a block reference on another layer stays on layer 0 when the drawing is saved.
- A table inside a block, such as a title block's, takes its table style's text height from DXF and DWG files, and keeps it when saved.
- Annotative text and other annotative objects inside blocks keep their annotation scales when the drawing is saved.
- The current multiline style and the Continuous linetype keep the spelling the file gave them when the drawing is saved again.
- Materials with colours, maps or other settings of their own are read from DWG files and kept when the drawing is saved, together with the layers that use them and the current material; a DXF's materials are kept when it is saved as DWG.
- DWG files keep their sun settings, render presets and page setups (with the view each page setup plots) when the drawing is saved as DWG or DXF, and a DXF's are kept when it is saved as DWG.
- Fields in DWG files (text that shows a drawing property, the date or the sheet number) are kept when the drawing is saved as DWG or DXF, and a DXF's fields are kept when it is saved as DWG.
- Image definitions no image uses, which AutoCAD lists as unreferenced in External References, are kept when a DWG or DXF drawing is saved.
- The note on what a DWG file left out no longer counts the annotative setting of objects, which is read.
- 3D solids AutoCAD saved without isolines open from DWG 2013 and later instead of being left out, and every solid keeps its identifier when the drawing is saved.
- Saving as DWG keeps the link between each raster image and its image definition (the image definition reactor), which was left out.
- Data other programs keep with a layout (its extension dictionary, such as a page setup) is kept when a DWG or DXF drawing is saved; it was left out.
- Plot style names that no layer or object uses are kept when a DWG or DXF drawing is saved, in the file's order; only the names in use were saved.
- Centred, right-aligned and other justified text, attribute definitions and attributes in DWG and DXF files no longer move when the drawing is saved without changing them; some moved because AutoCAD's fonts are wider or narrower than DraftCraft's.
- References to annotation scales that DraftCraft keeps without modelling, such as the scale lists of annotative objects from AutoCAD, still name their scales after saving as DWG or DXF; they were cleared.
- Visual styles in DXF files of AutoCAD 2010 from some other programs are kept when the drawing is saved as DWG; they were left out.
- Dimension settings a drawing overrides without saving them in its dimension style (in AutoCAD, the style shown as "<style overrides>") are kept when the drawing is saved as DWG or DXF, so AutoCAD draws new dimensions at the same size as before; the style's own values were saved instead. Editing the style in DraftCraft still makes its values current.
- More of a drawing's settings are kept when a DWG or DXF drawing is saved as DXF, among them paper space's UCS, the orthographic UCS origins, text quality and stacking, limit checking and some dimension settings; they were reset to their defaults.
- Saving a DWG or DXF keeps the linetypes the drawing's dimension settings name for new dimension and extension lines.

## 3.1.1

### New
- Gizmos in the 3D view: select objects in a 3D view and a move, rotate or scale gizmo appears in their middle, lined up with the UCS. Drag an arrow to move along an axis, a square to move in a plane, a ring to turn (whole degrees, keeping to 15° steps near them), or the scale gizmo to scale; or click a part, move the pointer and click again. The objects' edges show where they go, Escape puts the gizmo down, and each change is one undo step.
- Choose the gizmo on the Selection panel of the Solid tab (and of the 3D Modeling Home tab), from the right-click menu in a 3D view (Gizmo), or with DEFAULTGIZMO: Move, Rotate, Scale or No Gizmo.
- The Solid tab has a Modify panel with 3D Move, 3D Rotate, 3D Scale, 3D Align, 3D Mirror and 3D Array, so they are on the ribbon in 2D Drafting too. With objects selected in a 3D view, the right-click menu offers 3D Move, 3D Rotate and 3D Scale.

### Improved
- Ribbon buttons that show or hide something (View Cube, UCS Icon, Text Window, File Tabs, Status Bar, Command Line…) and the gizmo choices are lit while they are on, and the View Cube button shows a cube instead of the Orbit icon.

### Fixed
- View ▸ ViewCube ▸ On and View ▸ UCS Icon ▸ On no longer hide the ViewCube or the UCS icon when they already show: each menu has separate On and Off items.
- MIRROR keeps showing the mirrored copy while it asks whether to erase the source objects, instead of hiding it after the second point of the mirror line.

## 3.1.0

### New
- ACIS files: ACISIN (Insert ▸ ACIS File, or the ACIS File button on Insert ▸ Import) brings the solids of a .sat or .sab file into the drawing at its units, and ACISOUT (File ▸ Export ACIS, or Output ▸ Export ACIS) writes the selected 3D solids, or all of them, as a .sab (binary) or .sat (text) file. OPEN, IMPORT and EXPORT take .sat and .sab too.

### Improved
- In a 3D view with a tilted UCS, OFFSET, TRIM, EXTEND, FILLET, CHAMFER, STRETCH, BREAK, LENGTHEN and JOIN work on the objects in the UCS plane, with points picked on that plane; TRIM and EXTEND see edges parallel to it projected onto it, as AutoCAD does.
- Each model viewport's 3D view (its direction, visual style, perspective and lens) is saved in the drawing, DXF and DWG, and shown again when the drawing is opened; a viewport configuration saved with VPORTS keeps its 3D views too.
- UCS X, Y, ZAxis and Face tilt the UCS out of the XY plane (Face: click a solid's face). A tilted UCS can be saved, restored and moved with UCS Origin and 3 Point.
- The 3D tools are on the ribbon in 2D Drafting too: the Solid and Visualize tabs sit right after Home, so you no longer have to switch to the 3D Modeling workspace to make a box or turn the view.
- The 3D Modeling Home tab shows Sweep, Loft, Cone, Subtract, Intersect and Chamfer Edge as buttons instead of hiding them in drop-downs.
- In a 3D view, double-clicking the middle button (wheel) fits the model in the window.
- In a 3D view, the object under the cursor lights up before you click it, so you can see what a click will select.
- In a 3D view, drag a rectangle from empty space to select: left to right takes what is entirely inside (window), right to left takes what the rectangle touches (crossing); hold Shift to add to the selection. It works for selection prompts too.
- In a 3D view, clicking a point on a solid's face (with no snap) gives the point on that face, at its height, instead of a point on the XY plane under it, so you can start a line or a box on top of a solid.
- The 3D view's navigation bar has a Pan hand like the plan view's: press it, drag with the left button to pan, press it again (or Escape) to put it down.
- In a 3D view, a running command's rubber band and preview (the line being drawn, the box being sized) now follow the cursor, as they do in the plan view.
- In a 3D view, the axes in the corner follow the current UCS, so a tilted UCS shows which way its X, Y and Z point; a W marks the World UCS.
- PLAN now looks at the current UCS: with a tilted or turned UCS it shows the drawing from the UCS's +Z with its Y up the screen (PLAN World goes back to the usual plan view).
- In a 3D view with a tilted UCS, LINE, CIRCLE, ARC, ELLIPSE, POINT, RECTANG and POLYGON draw on the UCS plane: clicks land on that plane, typed points are in the UCS (a third number is the height above it), and the rubber band follows. In the plan view they draw as before.
- Dynamic UCS (F6, a button in the status bar, UCSDETECT): in a 3D view, while LINE, CIRCLE, ARC, ELLIPSE, POINT, RECTANG or POLYGON waits for its first point, the face of a solid under the cursor becomes the drawing plane, so you can draw straight onto a face; the corner icon shows the plane.
- In a 3D view, the height prompt of BOX, WEDGE, CYLINDER and CONE follows the cursor: a line stands up from the base, the footprint is drawn at that height with the number beside it, and a click takes it. You can still type the height.
- In a 3D view, FILLETEDGE and CHAMFEREDGE light up the solid edge under the cursor and take a click only on an edge; SOLIDEDIT's face removal, UCS Face and PRESSPULL light up the face under the cursor.
- Free Orbit (3DFORBIT, View ▸ Orbit, or Shift+Ctrl with the middle button): turn the 3D view in any direction with no stop at the poles, so a model can be looked at from underneath or turned upside down.
- Perspective (PERSPECTIVE, Visualize ▸ Views ▸ Perspective): the 3D view can show the model in perspective, near things bigger than far ones, and switch back to parallel. Orbit, pan, zoom, picking and Dynamic UCS work in it.
- Lens Length (LENSLENGTH, Visualize ▸ Views): set a perspective view's lens in millimetres, as on a 35 mm camera: a short lens sees more and exaggerates depth, a long one sees less and flattens it (50 mm by default).
- Lasso selection in the 3D view: press and drag round objects to select them, as in the plan view (a window lasso when you start rightwards, a crossing lasso when you start leftwards).
- PLINE, MOVE, COPY, ROTATE, SCALE and MIRROR work on a tilted UCS in a 3D view: points are taken on the UCS plane, ROTATE turns about the UCS Z axis and MIRROR mirrors across a line in the UCS plane.
- Several 3D viewports: with the model split into viewports (VPORTS), each keeps its own 3D view and visual style, or its plan view, and shows the model in it; click a viewport to make it current.
- The ViewCube's shortcut menu (right-click it) switches the 3D view between Parallel Projection and Perspective Projection.
- LIST shows a 3D solid's faces, edges, volume and bounding box, and the Properties data carries its faces, edges and volume.
- Solids with free-form faces (such as AutoCAD's lofts and sweeps, once edited) are saved without the repeated knots that left their surfaces creased inside a face in the file; the surfaces stay exactly where they were.

### Fixed
- A 3D sphere (and any solid face without edges) shows its outline in the plan view, and ZOOM Extents includes it.
- ZOOM Extents in a 3D view takes in objects off the XY plane where they are (drawn on a tilted UCS, or moved up or down), instead of framing them as if they lay at Z 0.
- While a command works on a tilted UCS in a 3D view, the command line no longer says that typed points are read in the World UCS: they are read in the UCS.
- In the Hidden and Conceptual visual styles, a sphere's outline is drawn whole instead of in dashes.
- Free-form (NURBS) 3D solids saved by DraftCraft describe each edge on its faces the way ACIS requires (on the edge's own parameter), one of the reasons AutoCAD refused to open them.
- Orbiting in a 3D view turns the model about its own middle. Before, it turned about the drawing's origin, so a model far from 0,0 (survey coordinates) swung out of the window.
- In a 3D view the right button works again: it ends the running command like Enter (hold it for the command menu), and with nothing running it opens the shortcut menu.

## 3.0.1

### Improved
- The ViewCube now also works in the plan view: click a face, edge or corner to enter that 3D view, or drag it to orbit out of the plan. Its top face still zooms to the extents.
- PRESSPULL: after you click a face or a closed area, click where the new face should end (in a 3D view seen from the side) instead of typing the height; 3D snaps work for it, and typing a height still does.

### Fixed
- Attach Image puts the picture where you can see it: it fills most of the view, centred, instead of being one drawing unit wide at 0,0 (a dot in a plan drawn in millimetres). Untick Fit to view to give its place and size yourself.
- Attach PDF Underlay can fit the page to the view the same way; Fit to view is on by default.
- The web version opens again: since 2.2.5 it showed only a blank page.
- In the web version, hovering with HATCH no longer stops the page.

## 3.0.0

### New
- 3D solids on macOS, Windows and Linux: BOX, WEDGE, CYLINDER, CONE, SPHERE, TORUS, EXTRUDE and REVOLVE make them; UNION, SUBTRACT, INTERSECT, SLICE, FILLETEDGE, CHAMFEREDGE and SOLIDEDIT Shell change them; SECTION, FLATSHOT, INTERFERE and MASSPROP measure and draw them. They sit on the 3D Modeling workspace's ribbon, and VPOINT, 3DORBIT, PLAN, the ViewCube and the visual styles (VSCURRENT: Wireframe, Hidden, Realistic, Conceptual, Shaded, Shaded with edges, Shades of Gray, X-ray) show them in 3D. The web version stays 2D for now.
- AutoCAD's 3D solids in DWG and DXF files open as solids you can edit, and are saved back as 3DSOLIDs; a solid you didn't change keeps AutoCAD's own description of it.
- STEP files (.step, .stp) open, import and export as 3D solids, with their parts' placements and colours.
- DSTV NC files (.nc1) open and import: steel plates, beams, channels, angles, tubes, tees and round bars become 3D solids with their holes, slots, copes and cut-outs, and what the drawing can't show the way the file did is listed. Without 3D, each face is drawn flat.
- NC1OUT (File ▸ Export NC1 Plate (DSTV), and Output ▸ NC1 Plate on the ribbon) writes a plate drawn as a closed polyline, with the circles and closed polylines inside it as holes and cut-outs, as a DSTV NC file for a cutting machine.
- SWEEP carries a circle, closed polyline or region along a line, arc, polyline, 3D polyline, spline or helix to make a 3D solid, with Alignment and Base point.
- LOFT makes a 3D solid through cross sections in the order you pick them, smooth or ruled, or from one section to a point.
- PRESSPULL pushes or pulls a face of a 3D solid, or pulls a closed area into a solid: drawn on a solid's face it adds to the solid or cuts a pocket or hole.
- 3D object snaps (3DOSNAP, F4, and the 3D Object Snap button on the status bar) snap to vertices, edge midpoints, face centres and the nearest point on a face in the 3D view, and enter the point with its height.
- 3DMOVE, 3DROTATE, ROTATE3D, 3DSCALE, MIRROR3D, 3DALIGN and 3DARRAY move, turn, scale, mirror, align and array objects in space, under Modify ▸ 3D Operations, with AutoCAD's prompts and aliases (3M, 3R, 3AL, 3A).
- LINE takes points in space: type x,y,z or @dx,dy,dz and the line keeps its height.

### Improved
- A point typed with a height (`x,y,z`) now sets the height of a CIRCLE, ARC or PLINE, and COPY and MOVE carry the height difference between their two points. They used to drop it.
- In the web version, the workspace menus show 3D Modeling greyed out, with a note that 3D solids are not available there yet.
- More STEP files open: solids whose edges miss their corners by a few microns are healed instead of refused, and a file that can't be opened says why.
- More STEP files open: solids with curved spline faces whose edges the file gives no surface curves for are no longer refused, and assemblies keep parts they used to leave out.
- NC1 plates and other solids with many holes open several times faster: a plate with 120 holes takes a fifth of the time it did.

### Fixed
- NEW typed at the command line, or a drawing opened by a script or an agent, now shows the drawing instead of leaving the Start page in front of it.
- Long thin faces of 3D solids, such as a beam's web, are no longer drawn in streaks in the shaded visual styles.
- MASSPROP gives a region's exact centroid and moments of inertia when it has arcs, the same as AutoCAD (they were measured on a fine polygon before).
- 3D solids with an elliptical edge, such as a cylinder cut at a slant, now open from DWG and DXF files instead of being left as unreadable objects.

## 2.2.5

### New
- -DIMSTYLE at the command line: Save the current settings as a style, Restore a style (by name or from a dimension), STatus, ? to list the styles, and Apply the current style to dimensions.
- An Update button on the Annotate tab (Dimensions panel) and "Apply to Selected Dimensions" in the Dimension Style Manager give dimensions a style.
- TXTEXP (Express Tools): explode TEXT and MTEXT into polylines that follow the glyph outlines, keeping the text's layer and properties. Alias: TXTEXPLODE.
- User coordinate systems: UCS and UCSICON set, save, restore, rename and delete named UCSs (Origin, 3 Point, Z, View, Object, World, Previous), and points you type, angles, ortho, polar and tracking, snap and grid, DIST, ID, DIMLINEAR, LISP points and `trans`, the status-bar coordinates, the UCS icon and the ViewCube label all follow the current UCS. Frames tilted out of the drawing plane are kept and saved but drawing stays in the World UCS until 3D arrives.
- The UCS, its saved UCSs and the UCS icon settings are read from and written to DXF files, for model space and for each layout.
- The menu bar, Quick Access Toolbar, file tabs, status bar and docked palettes are mirrored too in right-to-left languages: File is the rightmost menu, the palettes dock at the left, Undo's arrow points right, and the command line's history lines up on the right.
- The ribbon runs right to left in Arabic, Hebrew, Persian, Urdu, Pashto and Dhivehi: Home is the rightmost tab, panels and buttons start from the right, and a button's icon sits to the right of its label.
- Arabic, Hebrew, Persian, Urdu, Pashto and Dhivehi lay the interface out right to left: menus open to the left, window close buttons and scroll bars move to the left, and dialogs line up on the right. The drawing, numbers and what you type at the command line stay left to right.
- Help panel: press F1, type HELP or a natural question at the command line (e.g. “how do I draw a line”), use Help ▸ DraftCraft Help, or click the toolbar Help button to open a searchable, plain‑English Help. Results show the tool’s icon, a summary, numbered steps, where to find it (command, menu, Tool Sets, ribbon, shortcut), tips, related topics, and a Start button that runs it. The old Command Reference remains available, and HELP is listed there.
- Blocks palette: browse blocks in the current drawing, a recent list, and other drawings; filter by name, see thumbnails, and insert with explode and on‑screen placement.
- DIMSTYLE (also D, DST and Format ▸ Dimension Style) opens the Dimension Style Manager: set current, new, modify, override and compare styles, with a live preview and the Lines, Symbols and Arrows, Text, Fit, Primary Units and Tolerances tabs.
- HATCH opens a Hatch Creation ribbon tab: boundaries, a pattern gallery with live preview, color, background color, transparency, angle, scale, origin, annotative and Match Properties. With the ribbon off, a Hatch Creation window gives the same settings.
- OBJECTSCALE opens the Annotation Object Scale list to add or delete an object's scales, and Properties shows Annotative, the annotative scale, and the paper and model text heights of annotative text, dimensions and multileaders.
- Copy and paste work both ways between DraftCraft and AutoCAD LT for Mac, and pasting plain text creates an MTEXT.
- CETRANSPARENCY sets the transparency of new objects (ByLayer, ByBlock or 0–90), is saved in the drawing and shows in Properties when nothing is selected; the command line also suggests system variables as you type.
- MBUTTONPAN: with 1 (the default) dragging with the middle button pans; with 0 a middle click opens the object snap menu. Options has a checkbox for it.

### Improved
- The Dimension Style Manager's Primary Units tab now holds Precision (shown as 0.0000 or 1/16 to match the format), a Unit suffix list (inches, feet, mm, cm, m) next to the prefix/suffix field, and a sample of how a length will read.
- The New, Modify and Override dialogs of the Dimension Style Manager can now change every tab, not only Lines.
- Binary DXF files from AutoCAD R12 and earlier now open.
- Opening large DXF files uses much less memory and is faster.
- The web version downloads the font for your language when you choose it, so Arabic, Hebrew, Persian, Urdu, Pashto, Hindi, Marathi, Nepali, Bengali, Telugu, Tamil, Thai, Lao, Georgian, Japanese and Korean now work in the browser; other languages download nothing, and each font downloads once.
- The search box's hint ("Type a keyword or phrase") is now shown in every interface language instead of English.
- Saving a large drawing as DWG is much faster, because the preview picture stored in the file is no longer drawn at full detail; a text of millions of characters no longer runs out of memory when it is saved as DWG, exported or shown.
- The ribbon is now fully translated in Persian, Urdu, Pashto and Dhivehi, along with the other labels those languages still showed in English.
- The ribbon's tab names, panel titles and buttons are now translated in Arabic, Hebrew, French, Russian, Latin American Spanish and Chinese.
- STRETCH works as in AutoCAD: an arc keeps its bulge, hatch boundaries and leader points inside the crossing window move with the lines, a press-and-drag crossing window starts it directly, and the window is tinted like AutoCAD's.
- Selection windows follow the cursor exactly, ignoring snaps, grid and ortho; with PICKFIRST off, a selection is cleared when a command starts; and a click anywhere inside a text's box selects it.
- PDF underlays stay sharp when you zoom in and in plots: the visible part is drawn again at screen or plot resolution.
- HATCH's Pick Points works on large plans: it looks for the boundary near the click first, so it no longer fails on drawings with thousands of lines.

### Fixed
- Changing a dimension style or the drawing's units now updates the dimensions already in the drawing, including dimensions in DWG and DXF files, which kept their old numbers and units before.
- In a drawing opened from a DWG or DXF file, new dimensions now follow a change of units (such as Decimal to Fractional on the status bar); they kept the old format before.
- Switching a drawing to fractional inches no longer rounds dimensions to quarter inches in drawings started as metric: the dimension style takes the drawing's precision (1/16 by default).
- UPDATE (-DIMSTYLE Apply) now gives dimensions the current style together with its overrides and drops their own overrides, as in AutoCAD.
- TRIM, EXTEND, FILLET and CHAMFER now work on rays and xlines, as in AutoCAD: trimming an xline leaves a ray (or two), trimming a ray leaves a line or a ray, EXTEND runs a ray's start back to the boundary, and a ray used as a cutting edge only cuts ahead of its start. Before, TRIM did nothing on them.
- A spline stored by its fit points only, as other programs save one, now opens with the same shape AutoCAD gives it (up to 2 units different before), and a spline you draw through points has that shape too, so it looks the same in AutoCAD after a DWG save.
- Closed splines drawn through points are built as AutoCAD builds them and keep their shape where they close when a drawing is saved as DXF and opened again.
- A DXF file whose last section has no ENDSEC no longer gets an extra unknown object from its end-of-file marker, and sections whose SECTION or ENDSEC lines end in spaces are no longer lost.
- HATCH spline-edge boundaries are preserved through DXF and DWG load/save and render correctly (no conversion to straight segments).
- Annotative objects keep their authored scale: text, dimensions and multileaders now record and apply the base annotation scale so sizes match on load, display and save.
- Plot's Apply to Layout keeps everything chosen in the dialog (printer, plot style table, scale and options), so the next plot no longer goes back to the defaults.
- Tool Sets you hide stay hidden after DraftCraft restarts.
- Layouts whose paper origin is not 0,0 are no longer drawn and plotted shifted: title blocks line up on screen and in 1:1 plots.
- Dimensions whose style overrides were saved with a trailing NUL character, as some programs write them, keep their overrides (decimals, arrows, text) when opened.

## 2.2.4

### New
- When a phrase isn't translated into your language yet, it is shown in the closest language written in the same alphabet (Latin American Spanish for Spain's Spanish and Portuguese, Russian for Belarusian, Simplified Chinese for Traditional, and so on) before English. For Ukrainian, Romanian, Albanian, Uzbek and Somali, Interface Language asks which you prefer.
- Spanish comes in three versions: Español (España), Español (Latinoamérica) and Español (México). Latin America gets neutral Latin American Spanish, Mexico the same with Mexico's own words where they differ, and Spain a complete catalog in Spain's Spanish.
- The interface in 8 more languages: Amharic, Armenian, Burmese, Dhivehi, Khmer, Pashto, Sinhala and Portuguese as written in Portugal (Portuguese systems outside Brazil now pick it). The script languages need an installed font for their script; none has been reviewed by native speakers yet.
- The interface in 17 more languages: Bengali, Guarani, Hebrew, Hindi, Icelandic, Lao, Latvian, Lithuanian, Macedonian, Marathi, Nepali, Persian, Romanian, Slovenian, Telugu, Thai and Urdu. Languages in their own script need a font for it, installed or built in; they have not been reviewed by native speakers yet.
- The interface in 28 more languages: Afrikaans, Albanian, Azerbaijani, Belarusian, Bulgarian, Catalan, Croatian, Danish, Dutch, Estonian, Filipino, Finnish, Galician, Indonesian, Japanese, Kazakh, Kyrgyz, Malay, Mongolian, Norwegian Bokmål, Serbian (Cyrillic and Latin), Slovak, Somali, Swahili, Tajik, Uzbek and Zulu. They have not been reviewed by native speakers yet.
- FIELD: put dates, drawing and plot information, system variables and object properties (length, area, radius, layer…) in text that keeps itself up to date; the Field dialog opens from the Insert tab, the Text Editor tab and the text editor's shortcut menu, and UPDATEFIELD refreshes the values.
- Lasso selection: press and drag on the drawing to draw a freehand selection, a window when dragged rightwards and a crossing when dragged leftwards; Space switches to Fence while dragging. Turn it off in Options › Selection (Allow press and drag for Lasso).
- The selection options AutoCAD offers at every "Select objects" prompt: Previous, Last, Undo, Remove, Add, BOX, ALL and ? (which lists them).
- A Layout contextual tab on the ribbon in a layout, with new layouts, page setup, viewports (rectangular, polygonal, clip, lock), named views, viewport layers and plotting.
- The Block Definition dialog for BLOCK: name, base point, objects (retain, convert or delete), annotative, scale uniformly, allow exploding, block unit, hyperlink, description and "Open in block editor".
- The Write Block dialog for WBLOCK: write a block, the entire drawing or chosen objects to a file, keeping the objects or deleting them.
- DesignCenter browses folders for DWG, DXF and DWT drawings, shows the other open drawings and the drawings looked at before (Folders, Open Drawings and History tabs), and adds layouts and xrefs too.
- LAYERDLGMODE 0 opens the classic Layer Properties Manager, a dialog with OK, Cancel and Apply.
- The interface is available in Polish (Polski), Georgian (ქართული) and Tamil (தமிழ்): choose it in Edit › Interface Language, or let DraftCraft pick it on a computer set to one of them. Georgian needs the font that comes with release builds, and Tamil an installed Tamil font; without one the interface stays in English and the status line says so.

### Improved
- French, Russian, Arabic and Chinese now translate every part of the interface.
- The workspace button on the status bar and in the Quick Access Toolbar opens a menu of the workspaces, as in AutoCAD.
- TEXTEDIT and double-clicking a text or multileader edit the text in place, in the drawing, with the editor's shortcut menu (select all, symbols, change case, remove formatting, editor settings); Enter finishes a single-line text.
- The Block Editor tab has Linear and Point parameters, Move and Stretch actions, and attribute tools (Attribute Definition, Manage Attributes, Synchronize).
- The ribbon's Insert tab has a Data panel with Field, Update Fields, Data Link, Extract Data and Update Data Links.
- Dynamic blocks now do more when you change a value in Properties: rotation and flip parameters turn and mirror their objects, scale actions resize them, polar stretch and array actions work, and base point and alignment parameters and lookup tables are read and kept.

### Fixed
- A small drawing whose arrays, hatches or wide polylines would need billions of points no longer runs DraftCraft out of memory: the view draws what fits and stops there.
- AutoLISP routines that walk very long lists or call functions from callbacks yield in time, so a routine cannot freeze the window.
- Hostile names, paths and counts in xrefs, layouts, attribute extraction, MOCORO copies, tables and path arrays are refused or bounded instead of taking all the memory or time.
- Entities with a repeated handle, or a handle at the very top of the range, are no longer dropped when a DXF file is opened or saved.
- Drawings with tens of thousands of layers or blocks open in seconds instead of minutes.
- BREAK and TRIM keep the object's own handle, so groups, dimensions and other links stay on it; TRIM keeps a line's Z and a polyline's elevation and width, and PEDIT keeps the objects' height.
- Changing properties leaves objects on locked layers alone and says how many were skipped.
- JOIN joins onto the object you picked first, keeping it and its space.

## 2.2.3

### New
- The interface is available in Traditional Chinese (繁體中文), with the terms used in Taiwan: choose it in Edit › Interface Language, or let DraftCraft pick it on a computer set to Taiwan, Hong Kong or Macau.
- The Start page can begin a new drawing in centimeters, beside millimeters and inches; text, dimensions, linetypes and hatches are sized so the drawing prints as a millimeter one does. Options › Units of new drawings offers centimeters too, and a later New remembers the choice.

### Fixed
- DraftCraft and CADCraft can be installed side by side on Windows: installing one no longer removes the other or fails with an error. Updating DraftCraft still replaces an earlier DraftCraft.

## 2.2.2

### New
- DraftCraft starts on the Start page, as AutoCAD does: begin a new drawing in Metric (millimeters) or Imperial (inches), open a drawing or the sample, and choose your workspace. Your choice of units is remembered for the next New.
- Linux packages for Fedora, openSUSE and RHEL (.rpm) and for Arch Linux, Manjaro and EndeavourOS (a pacman package), for x86_64 and ARM64: DraftCraft appears in the applications menu and opens .dxf and .dwg files.

### Improved
- The status bar shows the drawing's unit as well as its format (for example "mm · Decimal" or "in · Architectural"), and its menu switches between millimeters, centimeters, meters, inches, feet and unitless.
- The window title shows the DraftCraft version with the drawing's name, for example "DraftCraft 2.2.2   Plan.dwg".
- The DraftCraft logo with its name no longer sits beside the menu bar: the application button already is the logo, so the menus (File, Edit …) start at the left edge.
- The About window says DraftCraft and its logo are trademarks of DraftCraft Engineering Ventures, the organization that makes DraftCraft.

### Fixed
- The diameter sign (%%c) no longer shows as a box in text that uses a TrueType font such as Arial: it draws as the font's own Ø.

## 2.2.0

### New
- DWG: DraftCraft reads and writes DWG with its own code, in every version from AutoCAD 2000 to 2018. The files it saves open in AutoCAD without recovery.
- DWG: drawings open much faster (100,000 layers in under a second) and keep far more: extension data, dynamic blocks, visual styles, materials, multileaders and tables.
- What's New: after an update, DraftCraft shows what changed in this window. Open it again from Help › What's New.
- ATTOUT and ATTIN (Express Tools): write block attribute values to a tab-delimited file, edit them in a spreadsheet, and read them back into the drawing.
- Drawing units on the status bar: see the length format at a glance, switch it, or open the Drawing Units dialog.
- Selecting with a window highlights the objects it will take while you drag.
- Installers: a Windows setup (.exe) and a Linux .deb that open .dxf and .dwg files, builds for Intel Macs and Linux ARM64, and a new DMG window on macOS.
- Update Now also updates a copy installed with the Windows setup: it closes DraftCraft, installs the new version with a progress bar and opens it again.
- In the browser, DraftCraft can be installed as an app, and its menus sit in the top row as on Windows.
- Your settings in one file: Export Settings and Import Settings (Manage › Customization, or CONFIGEXPORT and CONFIGIMPORT) save the theme, Options, units, grid and snap, lineweights, plot style and command aliases to a TOML file and read it back on any computer.
- The command line's AutoComplete learns which commands you use: the ones you run most, and most recently, move up the list, so typing LI soon offers LINE first if you draw lines more than you list. The arrow keys move through the suggestions, and Reset Suggestion Order in the command line's right-click menu forgets what was learned.
- AREATOTAL (Home › Utilities › Total Area): select objects to get their total area and perimeter and the total length of the open ones, with how many were measured; the totals can be placed in the drawing as text. AREA also totals several objects at once from scripts and agents, with objects to subtract.
- The Properties palette shows the Rho of a selected conic arc (an ellipse, parabola or hyperbola piece drawn with CONIC, or any spline of that shape) under Geometry, and typing a new value between 0 and 1 reshapes it; with several conics selected it shows their common Rho.

### Improved
- Arc length and jogged radius dimensions are saved as AutoCAD's own dimension types in DXF and DWG.
- Saving as DWG tells you about texts longer than a DWG text field can hold.
- Block Editor dynamic blocks keep their parameters and actions through a DWG save.
- Changing UNITS also updates the dimension styles that followed the drawing's units.
- Blocks and dimensions are picked on their lines and text, not anywhere inside their bounding box.
- The ribbon's layer list moves the selected objects to the layer you pick. Its bulb, sun and lock switch the layer, and the list stays open while you do.
- ARC: hold Ctrl (Cmd on macOS) to switch the direction, whichever way the arc is drawn.
- Command line: the history lines fade when the command line is not in use and step aside when the pointer is over them, so that part of the drawing can be edited.
- Command line: suggestions no longer cover the history window (F2), and a click on the drawing closes it.

### Fixed
- Update Now downloads from DraftCraft's new home on GitHub (DraftCraft-DEV/DraftCraft); since the move, 2.1.0 refused the new releases' files and only offered the release page.
- DWG: the materials AutoCAD 2027 puts in every drawing (ByLayer, ByBlock and Global) are kept when a DXF file from it is saved as DWG and when one of its DWG files is opened; before, they were left out.
- AutoCAD no longer reports an unknown header variable $CTABLESTYLE when it opens a DXF file saved by DraftCraft: the current table style is saved where AutoCAD keeps it.

## 2.1.0

### Picking near text
- Text at an angle is picked around its letters, turned with the text, not anywhere in a larger box around it. This applies to clicks, hover, crossing windows, TRIM/EXTEND edges and selection cycling.

### PDFs keep their curves
- PLOT and EXPORTPDF write arcs, circles, ellipses, splines and arc segments as true curves, not hundreds of short lines: smaller files that print smoother and edit properly in other programs.

### PDFIMPORT recognises geometry
- PDFIMPORT turns a PDF page into lines, arcs, circles, polylines with arc segments, splines, solid hatches and text, ready to save as DWG or DXF.
- A PDF written by DraftCraft, or by any CAD program that writes arcs as curves, comes back as the arcs, circles and polylines it was drawn with.
