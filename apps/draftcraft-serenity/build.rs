//! Builds the LibGUI shim for SerenityOS and links it into the binary, plus the linker arguments the window needs.
//!
//! On any other target this script does nothing: the shim, LibGUI and libcxxrt do not exist there.
//!
//! Layout it expects (override the first with `SERENITY_ROOT`):
//!   <serenity>/Build/x86_64clang/Root            the sysroot: libc.so, libgui.so, libc++abi.a, headers
//!   <serenity>/Build/x86_64clang/Userland/...    generated headers (LibIPC, WindowServer types)
//! and a clang at `/usr/lib/llvm-21/bin/clang++` (the same LLVM the Rust build uses through `--target`).
//!
//! Ported from the CadCraft SerenityOS port (`crates/serenity-gui/build.rs` and `apps/cadcraft-serenity/build.rs`).

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("serenity") {
        return;
    }
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap_or_default());
    let serenity = PathBuf::from(std::env::var("SERENITY_ROOT").unwrap_or_else(|_| {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/home/erkinalp".to_string());
        format!("{home}/cadcraft-port/serenity")
    }));
    let build = serenity.join("Build/x86_64clang");
    let sysroot = build.join("Root");
    let cxx_headers = serenity.join("../libcxx-headers/v1");
    let clang = std::env::var("SERENITY_CLANG").unwrap_or_else(|_| "/usr/lib/llvm-21/bin/clang++".to_string());
    let ar = std::env::var("SERENITY_AR").unwrap_or_else(|_| "/usr/lib/llvm-21/bin/llvm-ar".to_string());

    let shim_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ports/serenity/gui-shim");
    let shim_src = shim_dir.join("dcgui.cpp");
    println!("cargo:rerun-if-changed={}", shim_src.display());
    println!("cargo:rerun-if-changed={}", shim_dir.join("dcgui.h").display());
    println!("cargo:rerun-if-env-changed=SERENITY_ROOT");
    println!("cargo:rerun-if-env-changed=SERENITY_CLANG");

    let common: Vec<std::ffi::OsString> = vec![
        "--target=x86_64-serenity".into(),
        format!("--sysroot={}", sysroot.display()).into(),
        "-isystem".into(),
        cxx_headers.display().to_string().into(),
        "-I".into(),
        serenity.display().to_string().into(),
        "-I".into(),
        serenity.join("Userland/Libraries").display().to_string().into(),
        "-I".into(),
        serenity.join("Userland/Libraries/LibCrypt").display().to_string().into(),
        "-I".into(),
        serenity.join("Userland/Libraries/LibSystem").display().to_string().into(),
        "-I".into(),
        serenity.join("Userland/Services").display().to_string().into(),
        "-I".into(),
        serenity.join("Userland").display().to_string().into(),
        "-I".into(),
        build.display().to_string().into(),
        "-I".into(),
        build.join("Userland/Services").display().to_string().into(),
        "-I".into(),
        build.join("Userland/Libraries").display().to_string().into(),
        "-I".into(),
        build.join("Userland").display().to_string().into(),
        "-D__serenity__=1".into(),
        "-std=c++26".into(),
        "-fPIC".into(),
        "-fno-exceptions".into(),
        "-fno-omit-frame-pointer".into(),
        "-O2".into(),
        "-c".into(),
    ];
    let object = out_dir.join("dcgui.o");
    let mut cmd = Command::new(&clang);
    cmd.args(&common).arg(&shim_src).arg("-o").arg(&object);
    run(&mut cmd, &format!("compile {}", shim_src.display()));

    let archive = out_dir.join("libdcgui.a");
    let _ = std::fs::remove_file(&archive);
    let mut ar_cmd = Command::new(&ar);
    ar_cmd.arg("rcs").arg(&archive).arg(&object);
    run(&mut ar_cmd, "archive the LibGUI shim");

    println!("cargo:rustc-link-search=native={}", out_dir.display());
    println!("cargo:rustc-link-search=native={}", sysroot.join("usr/lib").display());
    println!("cargo:rustc-link-lib=static=dcgui");
    for lib in [
        "gui",
        "gfx",
        "ipc",
        "core",
        "corebasic",
        "coreminimal",
        "unicode",
        "url",
        "elf",
        "imagedecoderclient",
        "threading",
        "regex",
        "config",
        "syntax",
        "filesystem",
        "compress",
        "crypto",
        "riff",
        "textcodec",
        "crypt",
        "system",
    ] {
        println!("cargo:rustc-link-lib=dylib={lib}");
    }
    // The C++ runtime for this target: one shared library (ports/serenity/build-cxxrt.sh) holding libc++abi plus the
    // two pieces nobody else provides. Shared, so every DSO and the executable bind the same __dynamic_cast.
    println!("cargo:rustc-link-lib=dylib=cxxrt");

    // Linker *arguments* are not inherited from a library crate: `--rpath-link` so lld resolves the GUI libraries'
    // own NEEDED entries without being handed each one.
    let libdir = sysroot.join("usr/lib");
    println!("cargo:rustc-link-arg=-Wl,--rpath-link,{}", libdir.display());
}

fn run(cmd: &mut Command, what: &str) {
    match cmd.status() {
        Ok(status) if status.success() => {}
        Ok(status) => panic!("{what}: {cmd:?} exited with {status}"),
        Err(e) => panic!("{what}: cannot run {cmd:?}: {e}"),
    }
}
