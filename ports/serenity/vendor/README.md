# Vendored dependencies

Two crates cannot come from crates.io for this target: `libc` is a **git submodule**, `getrandom` is vendored source.
Both are pinned, so a clean checkout builds reproducibly.

```sh
git submodule update --init          # after cloning, and in CI: actions/checkout with `submodules: recursive`
```

## `libc/` (submodule)

[`erkinalp/rust-libc`](https://github.com/erkinalp/rust-libc), branch `draftcraft-serenity`, pinned to
`b0a4332f6692d5f885417b156b8ef24a09148037` — a fork of ADKaster's `serenity-on-main` branch. It is libc 0.2.191 plus
`src/unix/serenity/mod.rs` (the declarations `std` needs) and two small fixes for consumers the 2022-era fork predates
(`Default` for `timespec`/`timeval`, and the `madvise` hints `memmap2` uses).

It is a submodule rather than a copy in this tree so its history, its own tests and its licence files stay in one
place, and so the pin is a commit a `git submodule status` names — not 347 loose files.

Why it is a **patch** and not an optional dependency: `-Zbuild-std` builds `std` inside this workspace's dependency
graph, and `std`'s unix PAL calls `libc`. Without the replacement, `libc` has no SerenityOS declarations and `std` does
not compile for the target. The patch therefore applies to host builds too; the fork is API-compatible with 0.2.191 and
the host tests in this workspace run against it.

Licence: MIT OR Apache-2.0 (`LICENSE-MIT`, `LICENSE-APACHE` in the directory). Unmodified apart from the changes above,
which are in the fork's own commits.

**Exit condition:** the submodule and the `[patch.crates-io] libc` line are temporary. ADKaster (a SerenityOS core
contributor) is upstreaming the port in [rust-lang/libc#5681](https://github.com/rust-lang/libc/pull/5681); once a
crates.io `libc` release carries `src/new/serenity/`, delete both and build against the system crate — no fork, no
patch. The patch exists only because `std` cannot compile for the target without those declarations today.

## `getrandom/`

`getrandom` 0.4.3 from crates.io, plus `src/backends/serenity.rs`: SerenityOS has no `getrandom(2)`, so the backend
chunks `getentropy(2)` calls at the POSIX 256-byte limit. `src/backends.rs` has the `cfg(target_os = "serenity")` arm
that selects it.

Licence: MIT OR Apache-2.0. The added file and the three-line dispatch are the only changes; every other file is the
published 0.4.3 source.
