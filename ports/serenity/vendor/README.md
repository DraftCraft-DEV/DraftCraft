# Vendored dependencies and the libc pin

`getrandom` is vendored source here; `libc` is a pinned git dependency (nothing in this directory).

## `libc` (pinned git dependency, not vendored)

`[patch.crates-io] libc` in the workspace `Cargo.toml` points at
[`erkinalp/rust-libc`](https://github.com/erkinalp/rust-libc) branch `draftcraft-serenity-main`, pinned to
`1ec29905936135ca24fa0993c655be1e93b59938`. That commit is ADKaster's `serenity: Add initial support for SerenityOS`
(a libc 1.0.0-alpha.5 with `src/new/serenity/`, from [rust-lang/libc#5681](https://github.com/rust-lang/libc/pull/5681))
cherry-picked onto libc `main` at `81b0611` — his branch was 23 commits behind upstream when this was written, and the
pin is **1 commit ahead, 0 behind** current `main`. Cargo fetches it; no checkout, submodule or sibling directory.

Why a **patch** and not an optional dependency: `-Zbuild-std` builds `std` inside this workspace's dependency graph,
and `std`'s unix PAL calls `libc`. Without the replacement, `std` does not compile for the target. The patch matches
only the `1.0.0-alpha.5` requirement that `crates/engine` declares for the SerenityOS target (`std` asks for the same
version), so host builds keep the crates.io libc and never compile the fork.

Licence: MIT OR Apache-2.0 (his commit; the fork only adds the serenity commit on top of libc `main`).

**Exit condition:** the patch line and the `libc = "1.0.0-alpha.5"` bump in `crates/engine` are temporary. When
libc#5681 lands in a crates.io release, delete both and use the system crate — no fork, no patch, no git fetch.

## `getrandom/`

`getrandom` 0.4.3 from crates.io, plus `src/backends/serenity.rs`: SerenityOS has no `getrandom(2)`, so the backend
chunks `getentropy(2)` calls at the POSIX 256-byte limit. `src/backends.rs` has the `cfg(target_os = "serenity")` arm
that selects it.

Licence: MIT OR Apache-2.0. The added file and the three-line dispatch are the only changes; every other file is the
published 0.4.3 source.
