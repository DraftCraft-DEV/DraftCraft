// Copyright (c) 2026 DraftCraft Engineering Ventures {D.E.V.} and contributors.
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Names made from a part's mark: its block's and its files'.

/// The longest name made (before a number that tells two apart).
const MAX_NAME: usize = 100;

/// `mark` as a block name: characters a block name can't hold become `-`, and a mark that leaves
/// nothing (or would make an anonymous block) is `PART`. When `taken` says the name is another
/// block's, a number tells them apart: `P-104 (2)`.
pub fn block_name(mark: &str, taken: impl Fn(&str) -> bool) -> String {
    unique(&clean(mark, "PART"), taken)
}

/// `mark` as a file name without its extension, safe on every system: no folders, no device name,
/// no dot or space at its ends. Numbered like [`block_name`] when `taken`.
pub fn file_name(mark: &str, taken: impl Fn(&str) -> bool) -> String {
    let name = clean(mark, "PART");
    let name = name.trim_matches(['.', ' ']);
    let stem = name.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
    let numbered =
        |p: &str| stem.strip_prefix(p).is_some_and(|n| n.chars().count() == 1 && n.chars().all(|c| c.is_ascii_digit() || "¹²³".contains(c)));
    let device = ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str()) || numbered("COM") || numbered("LPT");
    let name = match name {
        "" => "PART".to_string(),
        n if device => format!("_{n}"),
        n => n.to_string(),
    };
    unique(&name, taken)
}

fn clean(mark: &str, empty: &str) -> String {
    let bad = |c: char| c.is_control() || "<>/\\\":;?*|,=`".contains(c);
    let name: String = mark.trim().chars().take(MAX_NAME).map(|c| if bad(c) { '-' } else { c }).collect();
    let name = name.trim();
    if name.chars().all(|c| c == '-' || c == '.') { empty.to_string() } else { name.to_string() }
}

fn unique(name: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(name) {
        return name.to_string();
    }
    // More names than a drawing has blocks.
    (2..=10_000_000u32).map(|n| format!("{name} ({n})")).find(|n| !taken(n)).unwrap_or_else(|| name.to_string())
}
