#!/bin/sh
# setup.sh — place the libc fork the workspace's `[patch.crates-io]` expects, once.
#
# `std` for SerenityOS needs libc declarations crates.io does not have (rust-lang/libc#5681 is unmerged), so
# Cargo.toml resolves `libc` to the 0.2-API fork with `src/unix/serenity/`. The fork is ADKaster's
# `serenity-on-main` branch; this script clones it next to the DraftCraft checkout (the sibling `../cadcraft-port`
# layout the CadCraft port used), unless it is already there.
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
target="$(cd "$root/.." && pwd)/cadcraft-port/libc-serenity"
if [ -d "$target/src" ]; then
    echo "libc fork already at $target"
    exit 0
fi
mkdir -p "$(dirname "$target")"
git clone --depth 1 -b serenity-on-main https://github.com/ADKaster/rust-libc "$target"
echo "cloned the libc fork to $target"
