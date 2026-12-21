# PR #197: STEP traced pcurves, knots in order (vetting note)

A note for whoever merges or takes over this pull request. Delete it after the merge: the record of
what the change did is `3D-roadmap.md` and `CHANGELOG.md`.

## The change

`traced()` in `crates/solid/src/acis/read.rs` builds a pcurve (a face-surface curve) for a STEP edge
that the file gives no pcurve for. It walks the edge's parameter interval `[t0, t1]` in 16 steps.
The last step was computed as `t0 + (t1 - t0) * 16 / 16`, which for some intervals rounds just past
`t1`. The pcurve's last knot then came after its closing knot, and the kernel refused the face with
"unordered knots".

Now the last parameter is `t1` exactly, and the others are clamped to at most `t1`.

Size: one function changed (about 3 lines), one test added, one CHANGELOG line, roadmap updated.

## What was checked

| Check | Result |
|---|---|
| Reversed or empty interval | `traced()` returns `None` unless `t1 > t0` (and finite), so the clamp cannot misfire. |
| Panics, indexing, arithmetic on input | No new ones: no `unwrap`, `expect` or indexing added; same arithmetic, clamped. |
| Regression test | `the_traced_knots_stay_in_order_where_the_end_rounds` (interval 0.06 to 0.57, which rounds past its end): failed before the fix, passes after; it also runs the kernel's `check_curve2` on the result. |
| Neighbouring tests | The other two `traced_tests` pass, on the branch with main merged in. |
| STEP corpus, 159 files (measured on the branch before the merges with main) | 118 → 122 open. The 4 new ones have positive volume. 98 re-read with the same volume. 0 files that opened before changed. |
| NC1 | Not touched by this change. |
| Full gate `cargo xtask ci --solids` | Passed before main was merged in (8 steps), and again on the head with main (3.3.1) merged in: all 9 steps passed (fmt, clippy, test, i18n, assets, layers, upstream-sync, wasm, wasm-solids). |

## What is not measured

- The corpus figures are from before main moved (#160 and later). The count has not been re-measured
  on current main; the roadmap says so ("count to be re-measured on main").
- The corpus files are customer and sample files kept outside the repository, so the run cannot be
  repeated from the repository alone.
- This fixes one cause of "unordered knots". The roadmap lists 12 files refused for that reason; some
  may have other causes.

## Merge notes

- It touches `CHANGELOG.md` and `3D-roadmap.md`, which every 3D pull request touches, so it conflicts
  with whatever merged just before it. Resolve by keeping both sides' lines. The roadmap's "Last
  updated" line and the log row for #197 should stay.
- No user-interface strings, so no translations are needed. No new assets.
- Safe to merge once CI is green on the head.
