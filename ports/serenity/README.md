# DraftCraft on SerenityOS

DraftCraft's Rust suite — the document model, the DWG/DXF readers, the command engine and the CPU renderer — running
as a native application on [SerenityOS](https://serenityos.org), with one `LibGUI` window.

![DraftCraft on SerenityOS: the ribbon, the sample bracket and the status strip](os-draftcraft.png)

*QEMU's own framebuffer, not a mockup: the window the port opens on a booted SerenityOS image.*

## What runs today (measured on a booted image)

| Piece | State |
|---|---|
| Core crates for `x86_64-unknown-serenity` | `geom`, `color`, `doc`, `fonts`, `render`, `dxf`, `dwg`, `io`, `engine` all compile and link |
| Window | one `LibGUI` window, the drawing painted by Rust into a pixel buffer, the OS font for the chrome's text |
| Ribbon | the **same** `TABS`, `QAT` and `APP_MENU` tables the egui frontend uses (moved to `crates/ribbon`), with all 183 icons drawn in code |
| Application menu | the same entries, dropped over the drawing; an entry runs its command, Escape or a click outside dismisses |
| Layers palette | docked on the right, opened from the ribbon's Layer Properties: colour swatch, current layer, and On/Freeze/Lock marks that toggle through the engine's `layer.*` commands |
| Properties inspector | docked like the palette, opened from `ui.panel.properties`: the selection's type, layer, colour, linetype, lineweight and handle, with "(varies)" across a mixed selection. The Layer row opens a pick list (`properties.set` on the selection, `layer.current` with none); the other fields are read-only for now |
| Drawing | the real renderer: display list from `draftcraft-render`, tiny-skia raster, dimensions, hatches, text, title block |
| Commands | typed at the command line (`LINE`, `CIRCLE`, `ERASE`, …), plus every ribbon button |
| Mouse | click places points / picks objects, drag pans, wheel zooms, `F` fits, `Tab` cycles the ribbon; the rubber band follows the cursor while a command runs |
| Files | opens `.dxf`, `.dwg` and `.json`; Ctrl+S saves through `draftcraft-io` |

Evidence, not description:

* `ports/serenity/e2e.py` boots the image, types `/bin/draftcraft-serenity --sample`, draws a line with two clicks and
  asserts the pixels: **10524** canvas-background pixels, **1079** application-bar pixels, and **74 of 101** samples
  along the clicked segment turned from background to ink. `PASS`.
* `cargo test -p draftcraft-serenity` (host): layout/hit round-trip for every ribbon button, tab hit-testing, a painted
  frame with the chrome colours, and a line drawn through the engine by two clicks.

![A line drawn in the window on SerenityOS](os-line.png)

*`LINE`, two clicks, Enter — drawn by the engine, rasterised by `draftcraft-render`, title turns `Sample*`.*

## How it is built

SerenityOS has no X11/Wayland and no Vulkan, and `rustc` ships no SerenityOS target. The port therefore looks like
the CadCraft port that came first (`~/cadcraft-port/cadcraft-rust/ports/serenity`), and reuses its infrastructure:

```
ports/serenity/
  targets/x86_64-unknown-serenity.json   the target spec (rust-lang/rust#164483 is still in review)
  bin/x86_64-serenity-gcc                the linker driver the spec names
  gui-shim/dcgui.{h,cpp}                 the one C++ file: LibGUI window, pixel buffer, input, OS font
  vendor/getrandom/                      getrandom 0.4 with a SerenityOS getentropy(2) backend
  make-image.sh                          Base + Root + the binary -> ext2 image, unprivileged
  boot.sh                                QEMU/KVM, kernel in -kernel, image as NVMe, QMP screenshots
  e2e.py                                 the pixel-checking end-to-end run above
crates/ribbon/                           the ribbon arrangement as data, shared by both frontends
crates/serenity-gui/                     the Rust half of the window: frame, text, chrome, icons, C ABI
apps/draftcraft-serenity/                the app: engine session, canvas, input, `--shot`
```

The `libc` patch is temporary: ADKaster (SerenityOS core) is upstreaming the SerenityOS declarations in
[rust-lang/libc#5681](https://github.com/rust-lang/libc/pull/5681). The pin is his commit rebased onto libc `main`
(1 ahead, 0 behind upstream at the time of writing), and when a crates.io release carries the declarations the patch
and the `crates/engine` version bump both go away (ports/serenity/vendor/README.md).

What this port took from the CadCraft port, unchanged in shape: the target spec and linker wrapper, the `std`-for-the-
target build (`-Zbuild-std=std,panic_abort` against a patched `libc`), the LibGUI C ABI (window creation, the
0xAARRGGBB → RGBA8888 blit, the recorded text runs drawn with the OS font, the file pickers), the image writer and the
QEMU harness. The CAD-specific half is new: DraftCraft's ribbon data, its renderer, its engine session and its icons.

### Building

Once, on the host (the CadCraft port's `OS-BUILD.md` has the detail — a SerenityOS checkout built with clang 21, its
`Root/`, `libcxxrt.so` and a clang that can target the triple). The libc fork the target's `std` needs is a **pinned git dependency** (`[patch.crates-io]` in the workspace
`Cargo.toml`, fetched by cargo — no submodule, no sibling checkout), and it is rebased onto current libc `main` rather
than left on ADKaster's older base:

```sh
ports/serenity/build.sh            # cross-builds the workspace's core crates
ports/serenity/build-gui.sh        # the window binary (shim + LibGUI + libcxxrt)
ports/serenity/make-image.sh      # Base + Root + bin/draftcraft-serenity -> disk-draftcraft.ext2
ports/serenity/boot.sh 60         # QEMU + a screenshot of the desktop
ports/serenity/e2e.py --disk /media/BNG/serenity-build/disk-draftcraft.ext2 \
                      --kernel ~/cadcraft-port/serenity/Build/x86_64clang/Kernel/Kernel
```

The host `--shot` path needs none of that: `cargo run -p draftcraft-serenity -- --sample --shot out.ppm` renders the
same frame the window shows (bitmap face instead of the OS font) on any machine, which is how the chrome's layout is
tested in CI.

## What is not there yet

Stated plainly, because a port that hides its gaps is a mockup:

* **Object snaps, ortho and polar** are not applied to clicks; the status toggles show their state but the point is
  taken raw. `draftcraft-engine::snap::osnap` is ready to wire in.
* **Panels besides the ribbon**: tool palettes and dialogs, and the inspector's colour/linetype/lineweight pickers. The
  ribbon, the application menu, the layers palette and the properties inspector (layer editing included) are there.

![The layers palette docked on the right, over the sample drawing](os-layers.png)
* **The OS font inside the drawing**: the chrome's text is drawn by LibGUI with Katica; text that belongs to the
  drawing goes through the renderer's own font path, which is what the desktop build does too.
* **Threads**: `rayon` builds for the target, but SerenityOS's kernel is single-core today, so parallel display-list
  building would have nothing to run on. That is a fact about the OS, not a gap in the port.

## Why this is worth doing

SerenityOS's `Ports/AvailablePorts.md` lists **371 ports and no CAD or engineering-design application** (the only
"cad" hit is SpaceCadetPinball). A drafting application with real DWG/DXF interoperability is a new class of workload
for the OS: large files, floating-point geometry, a rasteriser, and a dense, Windows 95-style UI.

## Licence and provenance

The port keeps DraftCraft's MIT OR Apache-2.0 licence. The code copied or adapted from the CadCraft SerenityOS port
(`getcadcraft/cadcraft-rust`, Apache-2.0) says so at the top of each file that carries it. Nothing here is taken from
Autodesk, Adobe or any proprietary product; the icons and the launcher art are drawn in code.
