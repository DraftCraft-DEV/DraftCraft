//! The web build has no clock in `std`: `std::time::Instant::now` and `SystemTime::now` panic on
//! wasm32 ("time not implemented on this platform"), and a panic there kills the page. Version 2.2.5
//! shipped a blank web app because one `Instant::now` ran every frame in the canvas. Code the web
//! build runs uses `web_time` instead; this test finds `std::time` clocks in the crates the web app
//! is built from.

use std::path::{Path, PathBuf};

/// The crates the web app is built from, below the apps.
const WEB_CRATES: &[&str] = &["geom", "dxf", "color", "doc", "fonts", "render", "constraints", "io", "engine", "ui-egui"];

/// Files that read the `std` clock only in code the web build does not run, and why.
const NATIVE_ONLY: &[(&str, &str)] = &[
    ("engine/src/autosave.rs", "the autosave clock is cfg(not(target_arch = \"wasm32\"))"),
    ("engine/src/atomic_write.rs", "temporary file names for writes to the file system, which the browser has not"),
    ("io/src/step.rs", "the STEP time stamp is cfg(not(target_arch = \"wasm32\"))"),
    ("io/src/roundtrip/corpus.rs", "the round-trip corpus tool, run natively"),
    ("ui-egui/src/fault.rs", "the crash report is cfg(not(target_arch = \"wasm32\"))"),
    ("ui-egui/src/gpu.rs", "the frame cap is cfg(not(target_arch = \"wasm32\"))"),
];

/// What a `std` clock looks like in source.
fn reads_std_clock(line: &str) -> bool {
    let code = line.split("//").next().unwrap_or("");
    if code.contains("std::time::Instant") || code.contains("std::time::SystemTime") {
        return true;
    }
    code.contains("use std::time::") && (code.contains("Instant") || code.contains("SystemTime"))
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n == "tests") {
                continue;
            }
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") && !path.file_name().is_some_and(|n| n == "tests.rs") {
            out.push(path);
        }
    }
}

/// Whether a top-level attribute line leaves out the item under it from the web build: unit tests
/// (`#[cfg(test)]`, `#[cfg(all(test, unix))]`).
fn test_only(line: &str) -> bool {
    line.starts_with("#[cfg(") && (line.contains("(test)") || line.contains("(test,"))
}

/// The lines of a source file the web build compiles, numbered from 1: top-level items under a
/// test-only attribute are left out, to their closing brace at column 0 or their `;`.
fn web_lines(text: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut lines = text.lines().enumerate().peekable();
    while let Some((n, line)) = lines.next() {
        if !test_only(line) {
            out.push((n + 1, line));
            continue;
        }
        // Further attributes and doc comments of the same item.
        while lines.peek().is_some_and(|(_, l)| l.starts_with("#[") || l.starts_with("///")) {
            lines.next();
        }
        let Some((_, head)) = lines.next() else { break };
        if head.trim_end().ends_with(';') {
            continue;
        }
        if head.trim_end().ends_with('}') && head.contains('{') {
            continue;
        }
        for (_, l) in lines.by_ref() {
            if l.starts_with('}') {
                break;
            }
        }
    }
    out
}

#[test]
fn the_web_build_reads_no_std_clock() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut found = Vec::new();
    for name in WEB_CRATES {
        let mut files = Vec::new();
        rust_files(&crates.join(name).join("src"), &mut files);
        assert!(!files.is_empty(), "no sources found for crate {name}");
        for file in files {
            let rel = file.strip_prefix(&crates).unwrap_or(&file).to_string_lossy().replace('\\', "/");
            if NATIVE_ONLY.iter().any(|(f, _)| *f == rel) {
                continue;
            }
            let text = std::fs::read_to_string(&file).unwrap();
            for (n, line) in web_lines(&text) {
                if reads_std_clock(line) {
                    found.push(format!("{rel}:{n}: {}", line.trim()));
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "std::time clocks panic in the web build; use web_time::{{Instant, SystemTime}}, or list the file in NATIVE_ONLY if the web build never runs it:\n{}",
        found.join("\n")
    );
}

#[test]
fn native_only_files_exist() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for (file, why) in NATIVE_ONLY {
        assert!(crates.join(file).is_file(), "{file} ({why}) is gone: remove it from NATIVE_ONLY");
    }
}
