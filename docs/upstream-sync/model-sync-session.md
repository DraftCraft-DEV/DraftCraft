# Session brief: bring CADCraft's new document-model abilities into DraftCraft

You are a Claude Code session working in `DraftCraft-DEV/DraftCraft`. Read `AGENTS.md`,
`docs/upstream-sync-plan.md` and `docs/upstream-sync/analysis/mechanics.md` before you start. This brief
is the owner's instruction for one track of work: the **document model and the Drawing** (`crates/doc`,
`crates/geom`, and the parts of `crates/io` and `crates/engine` that read, write or expose what the model
gains). It does not cover UI, commands outside the model, DWG/DXF codec structure or release tooling.

## 0. The owner's rules for this track (they outrank everything below)

1. **Bring nothing that interferes with our work.** Our developments past their model stay exactly as
   they are: 3D solids (`Solid3d`, `transform3`, ACIS, solids in DWG/DXF), dynamic-block authoring
   (`bparameter`, `baction`, `dynblock/author*`), the native DWG codec, NC1, UCS in 3D, visual styles,
   viewports' 3D views, annotation scaling, our What's New/CHANGELOG, our ribbon.
2. **Never replace how we do something that we do differently and better.** If upstream solves a problem
   we already solve, keep ours. Take their idea only where ours lacks the ability, and port it into our
   design.
3. **Architectural conflicts: our architecture wins.** Their file layout, module split, type names,
   traits, error types, crate boundaries and codec crates (`craft-dxf`, `craft-dwg`, `acadrust`) are
   never adopted to get a feature. Re-express the feature in our types.
4. **Always apply our renaming rules (section 3), and search for missed places extensively** before
   every commit. A single leftover `cadcraft`/`CADCraft` identifier, id or path is a defect.
5. **Be very careful.** Small PRs, each one feature, each provably harmless: our whole test suite
   passes unchanged. If one of our tests must change for a port to land, stop and ask the owner.

`AGENTS.md` still applies in full: never crash (no unwrap/expect/panic/indexing on input in non-test
code; input sizes capped), clean-room, attribution, everything is a command, required translations,
CHANGELOG line per user-visible change, `cargo xtask ci --solids` before every commit, PRs reviewed by
the owner, agents never merge. So do the two ArtCraft standards `AGENTS.md` adopts
(storytold/craft-contrib `standards/licences.md` and the Attribution section of `standards/clean-room.md`):

- **Ported code** keeps its upstream copyright and licence notice and gets an `ATTRIBUTION.md` row in
  "Ported code" with its source URL, commit and licence; a changed file says so in its header
  (licences.md, "Vendored and ported code"). Upstream is MIT OR Apache-2.0, so every port from it gets
  that row, however small.
- **Measurements are not restricted here.** ArtCraft's clean-room standard restricts work based on
  measurements of a proprietary program's output; that is their rule, not ours (`AGENTS.md`,
  "Clean-room"). Our rule is that we never examine a proprietary program's code; running AutoCAD and
  reading, measuring and analysing what it saves is interoperability. So an upstream commit whose
  behaviour was "measured in AutoCAD" or with `accoreconsole` is judged on its merits like any other:
  don't search for that phrase, and never skip, defer or remove anything because of it (owner's answer
  to D1, 2026-12-08).
- **Fixtures** (clean-room.md §4): an upstream test file may come over only with its provenance row
  (source URL and commit, licence, how it was obtained); customer files are never committed.
- **Formats** come from their public specifications (the DXF Reference, the ODA DWG specification);
  cite the sections in the module docs and the PR.

## 1. Where things stand

- Upstream: `storytold/cadcraft` (MIT OR Apache-2.0), public; clone read-only:
  `GIT_LFS_SKIP_SMUDGE=1 git clone --filter=blob:none https://github.com/storytold/cadcraft ../storytold/cadcraft`.
- **No shared git history.** Our history starts with a squashed import (`77c95f8`, 2026-11-07).
- **Fork base: upstream `df659744` (2026-11-05)** (`docs/upstream-sync-plan.md`, section 1).
- At the time of writing upstream HEAD is `8fc84a70` (2026-12-07), 1,620 non-merge commits past the base;
  `crates/doc` and `crates/geom` changed by about +9,976/−906 lines in 43 files.
- **Target:** pin one upstream SHA at the start of the session (the current HEAD unless the owner names
  one), write it in the ledger, and sync to it. Never chase a moving HEAD inside a PR.
- Already taken earlier (do not redo; verify they are present): the name index (`names.rs`), the
  reference-side dynamic-block execution (`dynblock/apply.rs`), the handle band, DoS bounds. Check each
  against the ledger and the code before you merge those files again.
- Entity kinds are the same on both sides, except our `Solid3d`.

## 2. What they have that we don't (the scope)

Verify each item yourself against the pinned target before you work on it. Each row is one PR, in this
order (layer order, least risky first):

| # | Feature | Upstream source (at target) | Our side today |
|---|---|---|---|
| M1 | **Geometry fixes**: HATCH by internal point keeps the arcs of its boundary (`81ec2264`, #1474); spline-fit and NURBS changes since the base | `crates/geom/src/region.rs`, `spline_fit.rs`, `nurbs.rs`, `spline.rs`, `curve.rs` | older versions. **Caution:** `docs/upstream-sync/analysis/spline-fit.md` and `geom/nurbs.rs` were "worst" hot files; our NURBS work feeds ACIS/3D. Take a change only with a failing test here first. |
| M2 | **Text extents**: MTEXT background mask (DXF 90/63/421/45, `a79b9fec` #3240); underline and overline inside the text box (`6d0da01e`); text with no height drawn at its style's, then the drawing's, text size (`4d796588`, `4f59ce55`); text that draws nothing has an empty box (`56388075`) | `crates/doc/src/extents.rs` (1,706 lines vs our 740), `entity/text.rs` | partial. Our annotative per-scale model (`anno.rs`, ANNORESET) is **ours**: do not take `97fed297`'s per-scale positions where our `anno.rs` already does it; compare behaviour, keep ours. |
| M3 | **Xdata as a model feature**: xdata exposed through entities, `properties.set` and AutoLISP's `-3` group (`e6bbf59c` #2469); a leader's DSTYLE override list parsed and refused as raw xdata (`ed7b6011` #3721) | `crates/doc/src/entity/xdata.rs` (new, 341 lines), engine properties/LISP | we keep xdata as raw tags; not exposed |
| M4 | **Proxy graphics**: `ACAD_PROXY_ENTITY` pictures (groups 92/160 and 310) decoded per the ODA public spec and drawn as read-only entities, with caps (16 MiB, 100k entities, 1M vertices, 64 matrices); proxy layer indices above 65,535; edge-on circles/arcs as lines; fill hatches out of picking/snaps (`85e0fca6`, `4c7b64d3`, `ebda56ea`, `de1fb500`, `87fb3f2d`, `d80c4cb3`) | `crates/doc/src/entity/proxy.rs` (new, 1,719 lines) | we keep proxy entities, draw nothing |
| M5 | **Data kept through open/save** ("foreign"): viewports keep their own UCS and settings through save and copy (`b778851b` #1484); RENAME keeps xdata, extension dictionary and reactors (`c370b1be` #1020); vertex identifiers compared in read orientation (`e9ac879b`); edited justified TEXT saved with its new baseline start (`f31ef9be` #3729); empty attribute definitions/attributes (`e3a39116`, `6443a237`) | `crates/doc/src/foreign.rs` (534 vs our 283), `entity/block.rs`, `entity/layout.rs` | partial. **Caution:** our viewports carry 3D views (step 31) and UCS in 3D; their viewport-UCS work must be merged into our viewport model, never replace it. |
| M6 | **Layouts and tables**: each layout saves its own LAYOUT flags instead of 1 (`241719d5`); every layout keeps its plot settings, Model included (`94d9e354`); page setup honours explicit inch paper units when MEASUREMENT is 1 (`1df2b829`); REFEDIT/REFCLOSE xref baseline (`27e408d9`, `39fca9e2`) | `crates/doc/src/tables.rs`, `entity/layout.rs`, `plotstyle.rs`, `refedit.rs` | partial |
| M7 | **Model-side fixes listed in the sync plan, section 3.0**: BREAK/TRIM/JOIN/PEDIT keep handles (`156d117d`, `4c875d94`, `061ecd1c`, `3c9b4be3`, `e20f5ed5`); `properties.set` respects locked layers (`0dcdf8d7`); quadratic root-dictionary open (`d6d16bd4`, `7867366a`) | engine and doc | **Our 3D/tilted-UCS versions of TRIM, BREAK, JOIN, PEDIT (step 32) are ours.** Reproduce each bug here with a failing test first; port only the handle-keeping idea. |

Out of scope for this track (separate decisions): upstream-only commands (EXTRIM, HATCHGENERATEBOUNDARY,
SCALETEXT, JUSTIFYTEXT, QLEADER, DIMOVERRIDE clear, Blocks palette, block libraries, WBLOCK pick,
REFEDIT levels, WHOHAS, PASTETABLE, `properties.describe`, the dash forms of HATCH/PAGESETUP/PAN/PLOT,
`document.next/prev`, `layout.newarea`, `menubar`, `toolbar`). List any whose model support you add, but
do not build the command in this track.

## 3. Renaming rules (apply to every byte you bring over)

From `docs/upstream-sync/analysis/mechanics.md` 3a; they reproduced our rebrand exactly (823 files
identical, 0 brand-only mismatches). Apply in this order, longest first:

| Upstream | Ours |
|---|---|
| `ai.storyteller.cadcraft` | `dev.draftcraft.draftcraft` |
| `github.com/storytold/cadcraft` | `github.com/DraftCraft-DEV/DraftCraft` |
| `ghcr.io/storytold/cadcraft` | `ghcr.io/draftcraft-dev/draftcraft` |
| `storytold/cadcraft` | `DraftCraft-DEV/DraftCraft` |
| `CADCRAFT` | `DRAFTCRAFT` |
| `CADCraft`, `CadCraft` | `DraftCraft` |
| `Cadcraft` | `Draftcraft` |
| `cadcraft` | `draftcraft` |

**Protected, never rewritten:** `CADCraft contributors` (the copyright holder; `NOTICE` keeps it
verbatim), `storytold/cadcraft-corpus`, `cadcraft-corpus`, and any `storytold/cadcraft@<sha>` or
`storytold/cadcraft#<n>` that cites the upstream source in `ATTRIBUTION.md`, `NOTICE`, commit trailers or
doc comments that credit upstream. `craft-*` names (`craft-fonts`, `craft-libs`, `craft-dwg`, `craft-ui`)
never contain `cadcraft` and stay as they are.

Beyond the brand, **our naming wins** wherever we chose differently:
- AutoCAD's names stay (D6): "Express Tools", not upstream's "Additional Tools".
- Our identifiers stay: if a type, function, field or module has our name for the same thing, the port
  uses ours (for example our `Solid3d`, `TileView3d`, `VisualStyle`, `UcsFrame`, our `names.rs` API).
  Map theirs to ours in the PR description.
- Our app identity values come only from `packaging/dev-family.json` (bundle ids, ProgIDs, registry
  keys, settings folders, token prefixes, URL schemes, env vars). Never take one from upstream.

**Extensive search before every commit** (all must print nothing except protected hits you can justify):

```bash
git diff origin/main -U0 | grep -E '^\+' | grep -inE 'cadcraft|cad_craft|cad-craft|storyteller|storytold' | grep -vE 'CADCraft contributors|cadcraft-corpus|storytold/cadcraft[@#]'
git grep -inE 'cadcraft|ai\.storyteller' -- crates apps xtask packaging | grep -vE 'CADCraft contributors|cadcraft-corpus|storytold/cadcraft[@#]'
git diff origin/main --name-only | grep -i cadcraft
git diff origin/main -U0 | grep -E '^\+' | grep -nE 'Additional Tools|craft_dxf|craft_dwg|acadrust|craft-dxf|craft-dwg'
cargo xtask family && cargo xtask assets && cargo xtask layers
```

Also search the **content** you merge for upstream-only identity: `CADCRAFT_` env vars, `.cadcraft`
folders, `cadcraft://` schemes, `CADCraftData`, `cadcraft-cli`, `cadcraft-control-` token files, test
fixture names. Check renamed paths too (`apps/cadcraft` → `apps/draftcraft`).

## 4. The method: three-way merge of their delta onto ours

We have no merge base in git, so build one from snapshots. The goal is to apply **only what upstream
changed since `df659744`**, never their file as a whole.

### 4.1 Tooling PR first (T0): `cargo xtask upstream-sync`

Build in `xtask` (std plus `serde_json`, shelling out to `git` like the rest of xtask), as designed in
`docs/upstream-sync-plan.md` 3.1 and `mechanics.md` 4. This session needs at least:

- `rules`: load and check `docs/upstream-sync/rules.json` (section 3's rules, protected strings, the
  forbidden names, the deny list `acadrust`, `craft_dxf`, `craft_dwg`, `craft-dxf`, `craft-dwg`, the flag
  list, areas, the ownership list, watermarks). JSON because xtask already reads it with `serde_json`; a
  TOML parser would be a new dependency.
- `vendor <sha>`: brand-rewritten snapshot of an upstream commit (blobs and paths), written with
  `hash-object`/`update-index --index-info`/`write-tree`/`commit-tree` onto a local, never-merged
  `vendor/cadcraft` ref. Never touches the work tree or `main`.
- `merge --area model --from df659744 --to <target> [--files <glob>]`: for each file under the area,
  `git merge-file -p --diff3 OURS BASE THEIRS` where BASE and THEIRS are the rewritten snapshots. Write
  results onto a `sync/model-<feature>-<date>` branch only. Print a table: clean / conflict / ours-only
  (kept) / theirs-only (new file, needs review) / deleted upstream (never delete ours automatically).
- `owned` (in `rules.json`): **ours-only paths** the merge never writes, even when clean. The model files
  only we have are `crates/doc/src/dynblock/author.rs`, `entity/solid3d.rs`, `entity/transform3.rs`,
  `visual_style.rs` and `crates/geom/src/bezier.rs` (`helix.rs` exists on both sides); also
  `crates/solid/**`, `crates/dstv/**`, `crates/dwg/**`, `crates/dxf/**`, `crates/io/src/dwg/**`,
  `crates/io/src/nc1.rs`, `crates/io/src/acis*`, and `crates/ui-egui/**` (out of this track). Extend it
  whenever you find another ours-only file; never shrink it without the owner.
- `ledger`: append rows to `docs/upstream-sync/ledger.tsv`
  (`upstream_sha, date, area, class, disposition, our_pr, reason`; dispositions
  `PULLED|ADAPTED|SKIPPED|DEFERRED`; reason codes from the sync plan).
- `commits --to <target>`: upstream's commits in the area since the watermark, each marked `open` or
  `ledger`.
- `check` (a `cargo xtask ci` step): the rules and the ledger parse, watermark SHAs are well formed, no
  conflict markers (`<<<<<<<`, `|||||||`, `>>>>>>>`) anywhere in the tree, and no forbidden name is left
  in `crates/` or `apps/` outside protected strings. (`packaging/` and the xtask family checks name
  CADCraft's identity on purpose and are not scanned.)

The merge marks a change that brings in a denied name `DENIED` and writes nothing; a change that adds a
flagged phrase (`Additional Tools`, upstream's name for AutoCAD's Express Tools) is reported for review
(D6). Upstream checkout: `--upstream DIR`, `$DRAFTCRAFT_UPSTREAM_DIR`, or `../cadcraft`; its origin must
be `storytold/cadcraft`.

T0 lands with unit tests of the rewrite (each rule, each protected string, a path rename) and of the
merge table on a tiny synthetic three-file example. No model change in T0.

### 4.1.1 The first dry run (T0, 2026-12-08)

`cargo xtask upstream-sync merge --to 8fc84a70` over `crates/doc crates/geom`, with 190 upstream commits
in range: 17 files unchanged upstream, 20 clean, 2 already in, 2 new (`entity/proxy.rs`,
`entity/xdata.rs`), 1 added on both sides (`names.rs`, taken earlier by hand), 15 with conflicts
(`anno.rs` 3, `dynblock/apply.rs` 8, `dynblock/reference.rs` 2, `entity.rs` 2, `entity/common.rs` 2,
`entity/region.rs` 2, `extents.rs` 4, `foreign.rs` 2, `lib.rs` 7, `tests.rs` 1, `geom/nurbs.rs` 6,
`geom/region.rs` 1, `geom/spline.rs` 1, `geom/spline/tests.rs` 1, `geom/spline_fit.rs` 1), and 3 denied
because their change uses `craft_dxf`/`craft-dxf` (`crates/doc/Cargo.toml`, `library/files.rs`,
`tables.rs`): those abilities (layout flags, plot settings, library files) are ported by hand.
A clean file is not yet a taken file: every merge result goes through 4.2, feature by feature.

### 4.2 Per feature PR (M1..M7)

1. **Pin the slice.** List the upstream commits for the feature between `df659744` and the target
   (`git log --no-merges df659744..<target> -- <files>`), read each one's message and diff, and record
   them in the PR body.
2. **Reproduce first.** Write the failing test here: the upstream test for the feature, renamed and
   adapted to our types, in our test module layout. For a fix, a test that fails on `main`. Commit it
   first on the branch so the PR shows red then green, and run it once with the change reverted.
3. **Merge the delta.** Run `xtask upstream-sync merge` limited to the feature's files. For a new file
   (proxy, xdata), still rewrite it, then re-shape it to our architecture: our module placement, our
   types, our error type, our caps style, our doc-comment voice. A new file is not exempt from rule 0.3.
4. **Resolve conflicts in our favour.** Where both sides changed a hunk: keep ours, then add their new
   ability on top by hand if it does not change our behaviour. Never resolve by taking theirs wholesale.
   If their change only makes sense with their architecture, write ours from their idea and mark the row
   `ADAPTED`.
5. **I/O is ours.** Reading and writing the new data in DXF and DWG is written by hand in our codecs
   (`crates/dxf`, `crates/io/src/dxf_*`, `crates/dwg`, `crates/io/src/dwg`), following the public specs
   (DXF Reference, ODA DWG spec). Never import from `craft-dxf`/`craft-dwg`/`acadrust`; do not even read
   `acadrust` (MPL-2.0, cross-checked against LibreDWG). Round-trip tests: DXF→DXF, DWG→DWG, DXF→DWG→DXF.
6. **Wire into our engine/render the way we do things**: properties through our `properties` command
   family, LISP through our LISP host, drawing through our display list; with `--features solids` too.
7. **Hostile input.** Every new reader path gets caps and a test in `hostile_dxf_does_not_panic` style
   (`crates/io/src/tests.rs`) and, where the engine is reached, `crates/engine/tests/panic_hunt.rs`.
8. **Prove nothing of ours moved**:
   - `cargo xtask ci --solids` and `cargo xtask ci` both pass;
   - `git diff origin/main --stat -- <ownership list>` is empty;
   - none of our existing tests changed (`git diff origin/main --stat -- '**/tests*' '**/*tests.rs'`
     shows only added tests, no edited or deleted ones; any exception needs the owner);
   - the 3D corpus runners still give the same counts (`crates/io/examples/nc1_corpus.rs`,
     `step_corpus.rs`, the ACIS set) when the owner's local corpora are available;
   - open the sample in the app and look (`AGENTS.md`, "Running and looking at the app") when the
     feature is visible.
9. **Rename search** (section 3) passes.
10. **Attribution** (licences.md, clean-room.md §5), in the same commit as the port:
    - **code:** a row in `ATTRIBUTION.md`, "Ported code": the files and items, "ArtCraft Team and the
      CADCraft contributors", `[storytold/cadcraft@<sha>](https://github.com/storytold/cadcraft/commit/<sha>)`,
      "MIT OR Apache-2.0 (`LICENSE-MIT`, `LICENSE-APACHE`); notice in `NOTICE`", and what was changed for
      DraftCraft; the file's header says it is adapted from `storytold/cadcraft@<sha>` and changed;
    - **test data:** a row citing `storytold/cadcraft@<sha>` (see the existing dynblock rows);
    - the upstream commits in the PR body and in `Upstream:` / `Upstream-Range:` / `Upstream-PR:`
      commit trailers.
    `cargo xtask assets` must pass; fix the record, never weaken the check.
11. **User-visible?** Add the CHANGELOG `## Unreleased` line in plain words; new UI strings get the eight
    required translations (ar, zh, fr, ru, es_419, it, zh_tw, he).
12. **Ledger** rows for every upstream commit in the slice: `PULLED`, `ADAPTED`, `SKIPPED` (with the
    reason: `superseded-by-ours`, `needs-3D`, `dwg-bridge`, `craft-dxf-cutover`, …) or `DEFERRED`.

## 5. Feature notes

- **M1 geometry.** Start from `81ec2264` (internal-point hatch keeps arcs) with its test. For
  `spline_fit.rs`/`nurbs.rs`, diff behaviour, not text: our NURBS feeds ACIS export and 3D. Take a hunk
  only with a failing test here; run the ACIS/solids tests under `--features solids`.
  Done in #157 (2026-12-08): `7007b3ee` (in its form at `8c980786`) and `6eb4096e`, spline corners at
  repeated knots and no duplicate samples; `fcf353c7` skipped (ours is better) with a guard test. Still
  to judge: `81ec2264`, `fe1c3eee`, `1f75a9fb`, `17888ad5`, `c2175377`, `08ea23ec`, the vlax-curve pair
  `d77d1b9e`/`7a780957` (engine), and the engine and io parts of the closed-spline commits `c36cc6af`,
  `93e22557` and `9a6f025c`, whose geometry came with the SPLINE fit port (`a3d31bbc`) but whose tests
  (`reverse_keeps_a_closed_spline_seam`, `autocad_closed_fit_spline_roundtrips`, ...) are not here yet.
- **M2 text extents.** Port the extents rules as functions over our `Text`/`MText`. The background mask
  needs model fields, DXF 90/63/421/45 in our reader/writer, the DWG equivalents from the ODA spec, a
  render pass (mask before text), and plot output (keep our Bézier output). Leave our `anno.rs` per-scale
  model alone; if their per-scale positions add something ours lacks, write it into `anno.rs`.
- **M3 xdata.** Our model keeps xdata as raw tags; add their typed view as a layer over our storage, not
  a replacement. `properties.set` and the LISP `-3` group go through our existing property and LISP code.
  The DSTYLE leader list must be recognised and refused as raw xdata the way AutoCAD stores it.
- **M4 proxy graphics.** New module in our `entity` layout; the decoded picture is read-only, kept with
  the proxy (never saved as separate entities), drawn on the proxy's layer rules; caps exactly as upstream
  or tighter. DWG: our codec must hand over the proxy's graphics bytes; DXF groups 92/160/310. Picking and
  snaps exclude fills. Test with hand-written fixtures (no customer files); upstream's fixtures get rows.
- **M5 foreign/round-trip.** Merge viewport UCS into our viewport model next to the 3D view we already
  save (step 31); one source of truth. RENAME keeping xdata/dictionaries/reactors goes through our
  `names.rs` index. Edited justified TEXT baseline and empty attribute fixes each with a round-trip test.
- **M6 layouts.** Per-layout LAYOUT flags and plot settings in our writer; page-setup inch rule; keep our
  plot output (Béziers) and paper defaults unless a failing test shows ours wrong.
- **M7 handle keeping.** Reproduce on our step-32 versions of BREAK/TRIM/JOIN/PEDIT (plan and tilted UCS).
  Keep our command code; add handle preservation.

## 6. Branches, PRs, commits

- Branch per PR from the latest `main` (or stacked on the previous open sync PR so they merge in order);
  name `claude/upstream-model-<feature>`; if the environment allows only one branch, use that one and
  open the PRs one at a time. Never run `merge --write` on `main` or `3D` (the tool refuses).
- Title `Upstream sync (model): <feature> cadcraft@df659744..<target>`. Open it as a draft while the
  work is unfinished and mark it ready when it is done and CI is green; the owner merges.
- PR body, in the order of craft-contrib `standards/pull-requests.md`: what the user gains (first line);
  what they saw; the cause (upstream has it, we don't); what changed and why this wide and no wider (the
  upstream commits taken, adapted, skipped and deferred, with why; the name map, their type → ours; the
  conflicts and how each went our way); the tests (names, what they check, that they fail with the
  change reverted); verification: what ran and where, and **what did not run** (a check that did not
  run is never reported as passed); proof from step 4.2.8; the rename-search output; the CHANGELOG
  line.
- Commit trailers: `Upstream-Range: storytold/cadcraft@df659744..<target>` (or `Upstream:` per commit),
  `Upstream-PR:` where known, plus the session's own attribution lines.
- Never commit to `main`; never merge; never push upstream or open PRs there (D9 needs the owner each
  time).

## 7. Stop and ask the owner when

- one of our existing tests would have to change, or a file on the ownership list would be touched;
- a feature only works by adopting their architecture, codec crates or module layout;
- a new dependency, asset or licence appears (gate in `docs/upstream-sync-plan.md` 3.2);
- the rename search finds something you can't classify;
- their behaviour contradicts ours and it isn't clear which is right.

## 8. Done means

T0 and M1–M7 merged (or explicitly deferred by the owner), the ledger covering every upstream commit
touching `crates/doc` and `crates/geom` between `df659744` and the target, `docs/upstream-sync-plan.md`
updated with the new watermark for the model area, and nothing of ours changed except by addition.
