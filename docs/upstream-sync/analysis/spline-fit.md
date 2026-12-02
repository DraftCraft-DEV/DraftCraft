# Fit-point spline rebuild: upstream's AutoCAD fit, and CONIC storage

Upstream: `storytold/cadcraft` 0f7940a9 (geometry and DXF spline code identical at 5f751ee3).
Fork base `df659744`. Question: can upstream's rebuild of a spline stored with fit points only
(made to match AutoCAD) come to DraftCraft without changing how CONIC arcs are stored in DWG?

**Answer: yes.** Conic arcs never reach the fit-point code. Ported with one correction (below),
the full test suite passes, and a new bit-for-bit conic test passes before and after the port.

## The finding, measured again

A DXF 2018 SPLINE with four fit points only (760,160) (770,175) (785,165) (795,180), degree 3,
written by ezdxf 1.4.5, opened and saved by `draftcraft-cli convert` (DXF and DWG):

| | control points | through the fit points | from AutoCAD's curve |
|---|---|---|---|
| DraftCraft 2.2.4 | 4 (one Bézier piece) | 1.1e-13 | up to 2.23 units |
| with this change | 6 (n + 2) | ≤ 1e-9 (test) | control points equal to 1e-9 |

The "misses its fit points by 0.0075" of the original report is the checker's sampling step:
the old curve does pass through its fit points (1.1e-13 at their chord-length parameters). The
real defect is the shape. DraftCraft interpolated with as many control points as fit points and
"not-a-knot" ends. AutoCAD uses chord-length knots that are the running chord length itself, two
more control points, and no curvature at a free end. The reference control points are ezdxf's
`fit_points_to_cad_cv`, which are exact ninths here because the three chords are equal.

## What each side changed since the fork

| File | DraftCraft | Upstream |
|---|---|---|
| `geom/src/nurbs.rs` | CONIC: `Spline::conic`, `conic_rho_through`, `conic_rho`, `with_conic_rho`, `conic_weight`; `H`, `elevate_bezier`, `bezier_pieces` made `pub(crate)` | allocation-free derivative (bit-identical, with an oracle test), `REVERSE` of a closed fit spline keeps its seam, `f64::midpoint` |
| `geom/src/spline_fit.rs` | `fit_with_derivatives` (AutoCAD 2013+ end derivatives, checked against AutoCAD's control points from ACadSharp's sample) | `chord_interpolate` (AutoCAD's open fit), `chord_closed` + `closing_tangent` (AutoCAD's closed fit, clamped), `fit_with_end_derivatives`, `sanitized_keeping_length`, `refit` and `transform` keep a tangent's length, banded `solve` |
| `geom/src/spline.rs` | none | `wraps`, `closes_smoothly`, `distinct_controls`, `control_copies`, banded solver with a dense oracle |
| `io/src/dxf_read/entities.rs` | `SplineParts` + `spline_from`, shared with the DWG reader | drop the repeated closing fit point; tolerance ≤ 1e-10 reads as none; tangents keep their length; `fit_with_end_derivatives`; `keeps_closing_tangent` |
| `io/src/dxf_write/entity.rs` | none | closed fit spline: closing fit point written again, seam tangent as 12/13 |
| `io/src/dwg/*` | DraftCraft's own DWG codec. A spline with fit points is written by its fit points only (scenario 2); 2013+ reads rebuild with the file's knot spacing | nothing; upstream has no DWG spline code |

`nurbs.rs` merged three-way (`git merge-file`) with one conflict: a visibility change next to a
lint attribute. All the conic code is DraftCraft's and is kept as it was.

## (a) Does the rebuild touch a conic?

No. A conic is `degree 2`, three control points, three weights, one span, **no fit points**
(`conic_weight` refuses a spline with fit points).
- **DXF read** (`spline_from`): it rebuilds only `!is_valid() && fit.len() >= 2` and reads the
  knot spacing only with `fit.len() >= 3`. A conic is valid and has no fit points, so it is kept
  as read. The closed-spline rules need `closed`, and a conic is open.
- **DXF write**: every changed line is inside `if !s.fit.is_empty()` or depends on `closed`. A
  conic's record (flag 4, groups 40/10/41) is byte-for-byte the same.
- **DWG write** (`spline_fields`): with no fit points it is written by control points
  (scenario 1, weights) as before. **DWG read**: scenario 1 goes to `spline_from` as above.
- **Edits**: `refit`, `fit_with*` and SPLINEDIT Close act on fit points. `transform` changes
  only tangents, and a conic has none.

Evidence: `fit_only_spline::conic_arcs_keep_their_weights_points_knots_and_rho_bit_for_bit`
saves nine conics as DXF three times in a row and as DWG at every version three times in a row.
They include end weights other than 1 and a Rho set the way Properties sets it. Degree, closed
flag, knots, control points, weights (as `f64::to_bits`), the absence of fit points and
`conic_rho()` come back bit for bit. **It passes on unchanged `main` and with the port**, and the
existing `conic_splines_keep_their_weights` and `conic_rho` tests pass too.

## Why the reader cannot change alone

DraftCraft's DWG writer stores any spline that has fit points by its fit points only, so opening
the file rebuilds it. If only the reader followed AutoCAD, a spline drawn in DraftCraft (the old
fit) and saved as DWG would open with another shape. The opposite already happens today: AutoCAD
rebuilds DraftCraft's DWG splines with its own fit, so they look different in AutoCAD. Drawing
and rebuilding must use one fit, which is what upstream changed (`Spline::fit_with`).
`a_spline_drawn_through_points_is_the_one_its_fit_points_rebuild` holds this.

## (b) The port, and one correction

Taken from upstream: `spline.rs`, `spline_fit.rs` and `spline/tests.rs` whole; `nurbs.rs`
merged; the reader rules in `spline_from` (so DWG gets them too); the closed-spline lines of the
DXF writer; SPLINEDIT Close (the open ends' tangents do not carry over). DraftCraft's
`fit_with_derivatives` is kept.

**Correction.** Upstream's `fit_with_end_derivatives` reads a stored tangent as the derivative
per unit of chord for every knot spacing. That matches AutoCAD for chord-length knots, whose
parameter is the chord length. With uniform or square-root knots the parameter runs over 0..1:
on AutoCAD's own SPLINE 434 (ACadSharp sample), upstream puts the second control point at
(306.60, 160.31), where AutoCAD has (254.71, 28.25). That is a factor of the chord length,
13.19. DraftCraft's `fit_with_derivatives` matches AutoCAD to 1e-9 there. So for open curves
with those spacings `fit_with_end_derivatives` uses `fit_with_derivatives` and keeps the
tangents' length, which keeps a refit or a save on the same curve. The DWG reader gives a
tangent that is not a unit (AutoCAD's) to `fit_with_end_derivatives`, and a unit one
(DraftCraft's direction) to `fit_with`, as before. Worth sending upstream.

Tests that changed, each the way upstream changed it, for the new AutoCAD behaviour and none
about conics. A closed fit spline is clamped now; uniform knots give one that wraps
(`pedit_splinedit`, `constraints::curves`). The chord fit's domain is the chord length, not 0..1
(`geom::tests`, `spline_options`). Three fit points and one tangent give five control points
(`spline_fit_data`). The centroid of a closed spline through a square's corners is AutoCAD's
(`snaps_more`). Added: upstream's `a_fit_only_spline_takes_its_end_tangents_with_their_length`
(AutoCAD 2024 control points) and `fit_only_spline.rs`.

Full suite: everything passes except `gpu_viewport_stencil`, which needs a GPU adapter the
container does not have and fails the same way without this change.

## Not taken, and what remains

- Upstream's grip and STRETCH changes for closed splines (`control_copies` users) are not
  ported. The geometry methods come along, unused for now.
- A DraftCraft spline with uniform or square-root knots *and* end tangents stores unit
  directions. AutoCAD reads those as derivatives of length 1 per unit of parameter, so in
  AutoCAD such a spline can differ from what DraftCraft shows. This was already so before, and
  this change neither causes nor fixes it.
