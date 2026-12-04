# Dimension styles and units: what was wrong and what changed

December 2026. A user report said DIMSTYLE misbehaves. Our own use showed three symptoms:

- dimension styles are hard to assign;
- units don't show on dimensions;
- it is hard to switch between fractional and decimal inches, in imperial drawings and in metric
  ones drawn in inches.

## How it was reproduced

With `draftcraft-cli` on `main` (1ac7909), before the fix:

| # | Test | Before |
|---|------|--------|
| 1 | Imperial drawing, a new 10 7/16 in dimension, default style | `10.4375`, no inch mark |
| 2 | UNITS to Fractional, a new dimension | `10 7/16`, no inch mark |
| 3 | UNITS to Architectural | `10 7/16"` (the only format that prints a mark) |
| 4 | The dimension saved to DXF, reopened, style set to Fractional with suffix `<>"` | **still `10.5000`**; a new dimension read `10 1/2"` |
| 5 | Same reopened drawing, UNITS to Fractional | **still `10.5000`** |
| 6 | Same, then UPDATE on the dimension | `10 1/2"`: the style was right, the dimension stale |
| 7 | Metric drawing, INSUNITS inches, Decimal | `10.44` (ISO-25 has 2 decimals) |
| 8 | Metric drawing, inches, UNITS to Fractional, 10 7/16 in | **`10 1/2`: a wrong value** |

## Causes

**A. Dimensions didn't follow their style or the drawing's units.** A dimension read from a DWG or
DXF file carries the `*D` block its program drew (`Dimension.block`), and the renderer draws that
block (`render/src/draw.rs`, `draw_dimension`). Grips, UPDATE, the Properties palette's Dim style and
per-dimension overrides cleared it. Editing a style (`dimstyle`) and changing the units (`units`,
`-units`, the `[drawing]` settings) didn't. So a dimension from a file kept its old numbers and units
after any style or units change. AutoCAD redraws a style's dimensions when the style changes.

**B. No way to assign a style from the interface.** "Set Current" affects new dimensions only.
`dimstyle.update` (Dimension ▸ Update) had no ribbon button, no manager button and no AutoCAD
command name. There was no `-DIMSTYLE`. The only route was the Properties palette, one selection at
a time.

**C. The unit controls were on the wrong tab.** Precision (DIMDEC) and Prefix/suffix (DIMPOST)
were under Text, not Primary Units. Precision was a bare integer meaning decimal places in some
formats and a denominator (1/2ⁿ) in others. Decimal and fractional formats print no unit mark
unless DIMPOST adds one, as in AutoCAD.

**D. Fractional rounded to quarters in metric drawings.** When the drawing's format changed,
`dim_styles_follow_units` moved a style's DIMLUNIT but kept its DIMDEC unless that equalled the
old LUPREC. ISO-25 has DIMDEC 2, which in fractional units means 1/4: 10 7/16 read `10 1/2`.

**E. The New, Modify and Override dialogs only edited Lines.** Every other tab said "Edit staged
values on other tabs as needed."

## What changed

| | Change | Where |
|---|---|---|
| A | `Drawing::regenerate_dims(styles)` clears the `*D` block of every dimension using those styles: model space, layouts and block definitions; not xrefs. `dimstyle` calls it when the style's values actually changed, and `dim_styles_follow_units` for the styles it changed (UNITS, -UNITS, the `[drawing]` settings). An edit that changes nothing keeps the file's geometry. | `doc/src/lib.rs`, `engine/src/cmd/props.rs`, `engine/src/units.rs` |
| D | A style that follows the drawing from a decimal format to a fractional one, or back, also takes the drawing's precision (LUPREC), because its own would now mean something else. A style set on purpose to its own format keeps it and its precision. | `engine/src/units.rs` |
| B | `dimstyle.update` takes `name` (default: the current style). Dimensions given the current style also take its overrides (the DIM* variables set apart from it) and drop their own, as AutoCAD's Update does. | `engine/src/cmd/annotate/edit.rs` |
| B | `-DIMSTYLE` with Save, Restore (by name or from a picked dimension), STatus, Apply and ?. | `engine/src/cmd/props/dash_dimstyle.rs` |
| B | An **Update** button on Annotate ▸ Dimensions, with a new icon, and **Apply to Selected Dimensions** in the Dimension Style Manager. | `ui-egui/src/ribbon.rs`, `icons.rs`, `managers.rs` |
| C | Primary Units holds Precision (a list showing `0.0000` or `1/16` for the format), Fraction format (fractional formats only), a **Unit suffix** list (none, `"`, `'`, mm, cm, m; Custom otherwise) beside the DIMPOST field, and a **Sample** of 10 7/16 as the style shows it. | `ui-egui/src/managers/dimtabs.rs` |
| E | The manager's seven editing tabs became one module (`managers/dimtabs.rs`) that edits a style in place. The manager sends only the fields that changed, and New, Modify and Override edit every tab. | `ui-egui/src/managers.rs` |

The new strings (button, tooltips, Primary Units labels, the -DIMSTYLE prompts) are translated in
Arabic, Simplified Chinese, French, Russian, Latin American Spanish, Italian, Traditional Chinese
and Hebrew.

## Tests

`crates/engine/tests/it/dimstyle_units.rs`:

- a style change and a units change redraw a dimension read from a DXF file (text and saved DXF);
- an unchanged style keeps the file's geometry;
- dimensions inside block definitions are redrawn;
- fractional inches in a metric drawing keep sixteenths;
- UPDATE with a named style and with the current style's overrides;
- -DIMSTYLE in its JSON form and at the command line.

`units_carry_into_the_dimension_styles_that_followed_them` in `dash_units.rs` now expects the new
precision rule. `managers/dimtabs.rs` has unit tests for precision labels, DIMPOST suffixes and the
changed-field list.

## How to check it in the app

1. Open a DWG or DXF with dimensions. In Format ▸ Dimension Style, Primary Units, set Fractional
   and Unit suffix Inches. The existing dimensions read `10 7/16"`.
2. On the status bar, switch the format between Decimal and Fractional. The dimensions follow.
3. Start a Metric drawing, set the unit to inches and the format to Fractional. A 10 7/16
   dimension reads `10 7/16`, not `10 1/2`.
4. Select dimensions, then use Annotate ▸ Dimensions ▸ Update, or the manager's Apply to Selected
   Dimensions, or type `-DIMSTYLE` ▸ Apply.

## Not done here

- A dimension style drop-down on the ribbon (AutoCAD has one on the Annotate tab). The Properties
  palette's Dim style list and Apply to Selected Dimensions cover assigning a style for now.
- Changing INSUNITS doesn't rescale a style's sizes. ISO-25's 2.5 text height stays 2.5 drawing
  units when a metric drawing is switched to inches, as in AutoCAD. Use the Standard style or
  DIMSCALE for inch work.
- The manager's older labels (the ones with DIM* names in brackets) are still English only.
