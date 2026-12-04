#!/bin/sh
# build.sh — cross-build DraftCraft's core crates for SerenityOS (x86_64).
#
#   ports/serenity/build.sh check            # cargo check the core stack
#   ports/serenity/build.sh build            # build it
#   ports/serenity/build.sh test             # the host tests of the core stack (same crates, native)
#
# Why each flag exists (measured in the CadCraft port; see README.md):
#   +serenity-std                     a nightly with the `rust-src` component
#   --target <json> -Zjson-target-spec  rustc has no SerenityOS target (rust-lang/rust#164483 is in review)
#   -Zbuild-std=std,panic_abort       there is no `std` for the target; the port builds one against its own spec
#   CARGO_PROFILE_DEV_DEBUG=0         the installed nightly crashes compiling `core` with debuginfo for this target
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../.." && pwd)"
cd "$repo"

cmd="${1:-build}"
shift || true
case "$cmd" in
    test)
        # the host's own test run: the same crates, native, no cross toolchain
        exec cargo test -p draftcraft-engine -p draftcraft-io --quiet
        ;;
esac

export PATH="$here/bin:$HOME/.local/bin:$PATH"
export CARGO_INCREMENTAL=0
export CARGO_PROFILE_DEV_DEBUG=0
export SERENITY_ROOT="${SERENITY_ROOT:-$HOME/cadcraft-port/serenity}"

exec cargo +serenity-std "$cmd" \
    --target "$here/targets/x86_64-unknown-serenity.json" \
    -Zjson-target-spec \
    -Z build-std=std,panic_abort \
    -Z build-std-features=compiler-builtins-mem \
    -j 6 \
    -p draftcraft-geom -p draftcraft-color -p draftcraft-doc -p draftcraft-fonts \
    -p draftcraft-render -p draftcraft-dxf -p draftcraft-dwg -p draftcraft-io -p draftcraft-engine "$@"
