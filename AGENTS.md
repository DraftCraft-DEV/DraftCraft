# DraftCraft — instructions for agents

DraftCraft is an open-source, pure-Rust 2D CAD and drafting application with a Windows-style ribbon
interface on macOS, Windows and Linux, plus a browser build (WASM). It reads and writes DWG and DXF, uses
AutoCAD's command names at its command line, and can be driven by agents (MCP, control channel, CLI).
Its upstream's copyright notice (MIT OR Apache-2.0) stays in `LICENSE-MIT` and `NOTICE`: the licence
requires it. The DraftCraft™ name and logo are trademarks of DraftCraft Engineering Ventures, the organization
that makes DraftCraft (`docs/brand/LICENSE-brand.txt`).

## Never crash
People trust DraftCraft with their drawings; a crash loses their work. **This outranks feature work.**
- **No panics in non-test code:** no `unwrap()`, `expect()`, `panic!`, `unreachable!`, `todo!`, `unimplemented!`; no `unsafe` (`unsafe_code = "forbid"`).
- **Errors are `Result<T, E>`** through the crate's error type and `?`. An unfinished feature returns an error or reports "not available yet"; it never panics.
- **Input-derived numbers are hostile** (DXF/DWG files, command-line text, MCP/control params): `get()` not `[i]`, checked arithmetic, no NaN casts, cap input-sized allocations and loop counts.
- **Bound recursion** (nested/cyclic block references: `MAX_BLOCK_DEPTH`).
- **Last-resort guard:** `Session::execute` and every step of an interactive command (`crates/engine/src/guard.rs`) run under `catch_unwind`; an escaped panic restores the drawing and reports an error. It does nothing on wasm, where a panic aborts.
- **Prove it:** every crash fix lands with a regression test (see `crates/engine/tests/panic_hunt.rs` and `hostile_dxf_does_not_panic` in `crates/io/src/tests.rs`).
- Every workspace crate manifest carries `[lints] workspace = true`; every production crate root carries `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]`.

## Non-negotiables
- **Clean-room.** Our rule is that we never examine a proprietary program's code: never read, disassemble, decompile or copy anything inside an Autodesk install, and take no proprietary code or information directly from the application software. Never copy Autodesk fonts (SHX), hatch patterns (`.pat`), linetypes (`.lin`), templates, CUI/PGP files, icons, artwork or help text; never commit screenshots of AutoCAD. What a program exchanges or outputs is not restricted, whichever program it is, AutoCAD included: running it as a black box with our own drawings (its UI, its command line, its console), and reading, writing, measuring and analysing the files it saves or exports so that DraftCraft reads them and writes what it reads, is interoperability and allowed. DWG and DXF files are such files: reading them, testing against them and keeping them in the repository as test drawings is allowed (a drawing kept here needs its row in `ATTRIBUTION.md` like any other file asset). File formats come from public specifications (Autodesk's published DXF Reference, the Open Design Alliance's public DWG specification), from the files themselves, and from our own tests. Other projects' clean-room rules are theirs, not ours: ArtCraft's (storytold/craft-contrib `standards/clean-room.md`) restricts work based on measurements of a proprietary program's output; we have no such rule, so don't apply it here, and don't remove, skip or defer work because it would break it. Never copy or link GPL/LGPL/AGPL code (LibreDWG, LibreCAD, QCAD, FreeCAD's planegcs, SolveSpace, OpenCASCADE) — don't even read their sources.
- **Assets.** DraftCraft contains **nothing taken from an Autodesk, Adobe or Avid product — ever** (their iconography, images, fonts, patterns, artwork, presets), and no brand marks other than DraftCraft's own. Openly licensed material is a different matter and follows **Attribution** below, whoever made it. Every icon is drawn in code (`crates/ui-egui/src/icons.rs`), every hatch pattern and linetype is our own definition (`crates/doc/src/library.rs`), the drafting font is our own (`crates/fonts/src/stroke.rs`). Any file asset must be original, public domain/CC0, OSI-licensed or redistributable Creative Commons, and **must have a row in `ATTRIBUTION.md`** with author, source and licence (`cargo xtask assets` enforces it).
- **Fonts** come from [`storytold/craft-fonts`](https://github.com/storytold/craft-fonts), an optional build input (`CRAFT_FONTS_DIR`, embedded by `crates/fonts/build.rs`), never a `Cargo.toml` dependency and never committed here. Code and tests must work without it.
- **Everything is a command.** User-visible behaviour = a command in `crates/engine/src/cmd/*` (`CommandSpec`: id = AutoCAD's command name in lower case, label, menu path, shortcut, aliases, params doc, `enabled`, JSON `run`, optional `interactive` prompt machine) + tests. UI-only commands live in `crates/ui-egui/src/menus.rs` (`UI_COMMANDS`). The ribbon, menus, command line, scripts, CLI, control channel and MCP all reach the same commands.
- **Every app has its own identity, whoever makes it.** DraftCraft and SteelCraft are the DEV family, made by DraftCraft Engineering Ventures {D.E.V.} (GitHub `DraftCraft-DEV`; DraftCraft was forked from CADCraft); CADCraft (ArtCraft, `storytold`) and SolidCraft (Tangency Labs, `tangency-labs`) belong to other communities and are not DEV apps. All four install side by side, so no installer upgrade code or component GUID, registry key, ProgID, bundle id, Linux app id, package or binary name, settings folder, token prefix or URL scheme is shared between any two of them. They are listed in `packaging/dev-family.json`, which also says which apps are DEV apps (`devApps`) and which are not (`otherApps`): `cargo xtask test` checks them, `cargo xtask family` checks that every DEV app's copy of the table agrees, and a fork or rename gets new values in the same change (`docs/app-identity.md`).
- **Programmatic calls never open dialogs.** `engine.execute` runs the JSON form with defaults; only ribbon/menu invocation starts the interactive prompt sequence.
- **Layering** is enforced by `cargo xtask layers`: L0 `geom`, `dxf` → L1 `color`, `doc` → L2 `fonts`, `render`, `constraints` → L3 `io` → L4 `engine` → L5 `ui-egui`, `mcp` → apps. Nothing below L5 depends on egui/eframe/winit/wgpu/rfd.
- **The UI is thin**: panels read engine state and act through `app.run(id, params)` / `app.start(id)` / `app.cmdline(text)`. Colours come from `theme::Tokens`.
- **Time goes through `chrono`.** Never hand-roll calendar conversion.
- **Rust only** (no handwritten JS/TS). **Never break wasm** (`cargo xtask wasm`).

## Attribution
We follow ArtCraft's rules on this (storytold/craft-contrib `standards/licences.md` and the Attribution section of `standards/clean-room.md`), so that a pull from upstream never has to be re-judged.
1. **Third-party material may ship if its licence allows redistribution and is on the allowlist, shown from its original source:** ISC, MIT, BSD-2-Clause, BSD-3-Clause, Apache-2.0, Unicode-3.0, Zlib, BSL-1.0, 0BSD, Unlicense, IJG, NCSA, CC0-1.0, CC-BY-4.0, CC-BY-SA-4.0, OFL-1.1, Ubuntu-font-1.0, Bitstream-Vera, public domain. Who made it does not matter: Foxit's fonts from PDFium (BSD-3-Clause), Adobe's CMap tables (BSD-3-Clause) and an Adobe-designed OFL font are fine. A licence not on the list needs the owner's decision first.
2. **Every such asset keeps its notice, in the same change that adds it:** a row in `ATTRIBUTION.md` (path, title, author, source with version, licence, how it was made or changed), and its licence text in `NOTICE` when the licence requires reproducing it (BSD, MIT, Apache-2.0, OFL, IJG, CC0...). **An asset bundled through a dependency, or embedded in a crate we use, gets a row and a notice too.**
3. **Still never allowed, whatever it is called:** anything taken from a proprietary product, its installer, website or documents (fonts it installs, icons, presets, templates, SHX, PAT and LIN files, sample files), also traced, redrawn or lookalike copies; "free for personal use" material; anything whose licence you cannot show from its original source. A font installed on the user's computer may be read at run time but is not embedded, shipped or committed.
4. **Unclear origin or licence:** leave it out, or ask the owner.
5. **Where fonts live:** font files come from storytold/craft-fonts (optional `CRAFT_FONTS_DIR`), never committed here. A font a dependency embeds is allowed under rules 1 and 2.
6. `cargo xtask assets` must pass; fix the record, never weaken the check.

## The interface is Windows-style
- The window top is `crates/ui-egui/src/ribbon.rs`: application button and menu, Quick Access Toolbar,
  search box, ribbon tabs (`TABS`) and their panels. A new user-facing command gets a place there, in the
  panel AutoCAD on Windows puts it in, with an icon drawn in `icons.rs`.
- No macOS-style tool bar or Tool Sets strip: the Tool Sets and the docked palettes are optional panels,
  closed by default and opened from the ribbon's View tab.
- **Required languages.** English is the source and the default; command names (AutoCAD's, typed at the
  command line), command IDs and icons stay English in every language. Every new interface string gets,
  in the same change, a translation in the languages our developers speak natively: the other five
  official languages of the United Nations and Italian and Traditional Chinese:
  - Arabic `ar.tsv`, Simplified Chinese `zh.tsv`, French `fr.tsv`, Russian `ru.tsv`, and Spanish as
    Latin American Spanish `es_419.tsv` (Mexico's `es_mx.tsv` overlay inherits it; Spain's `es.tsv` is
    not required and may follow later);
  - Italian `it.tsv` and Traditional Chinese `zh_tw.tsv`;
  - Hebrew `he.tsv`: a significant community throughout the world, with an alphabet of its own and so no
    fallback language.
  The other languages may follow later, in their own change; until then they show the English string.
  Menu entries in `zh.tsv` are checked by a test. Details: `docs/localization.md`, "Required languages".
- **Fallback languages.** A missing string shows in the closest language written in the same alphabet
  (`i18n::fallbacks`, enforced by a test), then English. Where the choice is political or a matter of
  preference (`i18n::close_call`: Ukrainian, Romanian, Albanian, Uzbek, Somali), the user chooses in
  Interface Language; automation gets English unless `ui.language` names a fallback. Map a new language
  there when it is added. Details: `docs/localization.md`, "Fallback languages".

## Running and looking at the app
- `cargo run --release -p draftcraft -- --sample --control PORT` (sample drawing + control channel). Pick a free port.
- Drive it with JSON lines on `127.0.0.1:PORT`; each request carries the token from `~/.cache/draftcraft-control-PORT.token`:
  - `{"id":1,"method":"cmdline.input","params":{"text":"circle 0,0 5"},"token":"…"}` — type at the command line exactly like a user.
  - `{"id":2,"method":"engine.execute","params":{"command":"line","params":{"points":[[0,0],[10,0]]}},"token":"…"}` — JSON form.
  - `{"id":3,"method":"ui.screenshot","params":{"path":"/tmp/shot.png"},"token":"…"}` then read the PNG.
  - Methods: `crates/ui-egui/src/control.rs`; protocol doc: `docs/control-protocol.md`.
- **For UI work, look at the result** (screenshot, read the PNG). `DRAFTCRAFT_CONFIG_DIR=<empty dir>` starts with fresh settings; `DRAFTCRAFT_LOCALE=en` forces the language.
- Headless: `draftcraft-cli run --sample --script 'LINE 0,0 10,10\n' --export out.png`; `draftcraft-cli info file.dxf`; `draftcraft-cli mcp`.
- Shell gotcha: `mv`/`cp` may be aliased interactive — use `/bin/mv -f` / `/bin/cp -f`.

## Release notes (What's New)
- `CHANGELOG.md` is built into the app (`crates/ui-egui/src/whats_new.rs`): at the first start after an
  update, the What's New window shows the sections of the versions the user skipped, once; Help ▸
  What's New opens it any time. Nothing is fetched to show it.
- **Every user-visible change adds a line under `## Unreleased`** in `CHANGELOG.md`, in the same commit:
  plain words for users, one `- ` line per change (not wrapped), under `### New`, `### Improved` or
  `### Fixed`. Internal work (tests, CI, refactors) gets no line.
- **Releasing:** `cargo xtask version set X.Y.Z` (also when `Cargo.toml` already says X.Y.Z) moves the
  Unreleased lines into `## X.Y.Z`, and refuses a version that has no notes. A test
  (`the_changelog_has_notes_for_this_version`) fails while the version in `Cargo.toml` has no section.

## Branches: main is always releasable
- **Every change goes through a pull request the owner reviews.** Agents never merge and never commit
  directly to `main` or `3D`, unless the owner gives permission for that one change.
- **3D is on `main`** (the `3D` branch was merged in PR #100). 3D fixes and features go to `main` as draft
  pull requests, one per fix, merged by the owner in ascending number; a new branch starts on top of the
  previous open PR so they merge cleanly in order. Every 3D pull request carries `3D-roadmap.md` updated as
  if it were merged.
- DWG and DXF work goes to `main` too, ACIS data in DWG included.
- Any other long piece of work that is not ready to ship gets its own branch the same way.

## Quality gates
- Before every commit: `cargo xtask ci` (fmt, clippy -D warnings, tests, assets, layers, wasm). A change that touches solids also runs `cargo xtask ci --solids`.
- Three tests fail only on macOS and pass on Linux CI: two need file names that APFS refuses
  (`read_file_refuses_a_name_that_is_not_unicode`, `usage::non_unicode_output_names`) and one needs an
  installed Thai font (`thai_marks_stack_in_an_installed_font`).
- `.github/workflows/ci.yml` runs the checks on every push; `.github/workflows/release.yml` builds every
  package (macOS DMG, Windows, Linux) when a `v*` tag is pushed (see `docs/releasing.md`).
