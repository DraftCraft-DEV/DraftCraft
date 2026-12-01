//! `cargo xtask web-fonts <craft-fonts checkout> <site dir>`: put the interface fonts the web
//! build downloads on demand next to it.
//!
//! The web build embeds no fonts (`crates/fonts/build.rs`). This copies, from a craft-fonts
//! checkout, one Regular face per script the interface needs into `<site>/fonts/`, each named by
//! its manifest SHA-256 (`noto-sans-arabic-63111b5b2e07a1b2.ttf`) so it never changes under one
//! name: browsers and the service worker keep it across DraftCraft releases, and fetch it again
//! only when craft-fonts changes the font. Each face's licence file and craft-fonts'
//! `ATTRIBUTION.md` go with them. The faces are listed in `<site>/index.html`, in a
//! `<script type="text/plain" id="draftcraft-web-fonts">` block the app reads at start
//! (`draftcraft-ui-egui`'s `web_fonts`); the block also keeps the service worker's clean-up from
//! deleting the saved fonts, as it keeps any hashed file the page names.

use std::path::{Path, PathBuf};

/// Scripts (ISO 15924) the interface shows that need a face of their own (`theme::ui_script`,
/// plus Japanese, Chinese, Korean, Arabic, Georgian and Tamil, which `theme` handles itself).
const SCRIPTS: [&str; 20] = [
    "Jpan", "Hans", "Hant", "Hang", "Kore", "Arab", "Geor", "Taml", "Hebr", "Deva", "Beng", "Telu", "Thai", "Laoo", "Ethi", "Armn", "Mymr", "Thaa",
    "Khmr", "Sinh",
];

/// Family-name prefixes AGENTS.md bars (no Adobe fonts, ever), as `crates/fonts/build.rs` does.
const BARRED_FAMILIES: [&str; 5] = ["Source Han", "Source Serif", "Source Sans", "Noto Sans CJK", "Noto Serif CJK"];

/// Licences a served face may have (AGENTS.md, Attribution).
const LICENCES: [&str; 3] = ["OFL-1.1", "Apache-2.0", "Ubuntu-font-1.0"];

/// The largest face copied (CJK faces are 15–20 MB; GitHub Pages refuses files over 100 MB).
const MAX_FONT_BYTES: u64 = 96 * 1024 * 1024;
/// The largest manifest read; the real one is a few KiB.
const MAX_MANIFEST_BYTES: u64 = 1 << 20;

/// The id of the page's font list.
pub const INDEX_ID: &str = "draftcraft-web-fonts";

pub fn run(args: &[&str]) -> Result<(), String> {
    let [fonts, site] = args else {
        return Err("usage: cargo xtask web-fonts <craft-fonts checkout> <site dir (dist/web)>".into());
    };
    let faces = copy(Path::new(fonts), Path::new(site))?;
    println!("web-fonts: {} faces in {}/fonts", faces.len(), site);
    for f in &faces {
        println!("  {} ({}): {}", f.family, f.scripts, f.file);
    }
    Ok(())
}

/// A face put on the site.
#[derive(Debug, PartialEq)]
pub struct Served {
    pub family: String,
    pub scripts: String,
    /// Its name in `fonts/`.
    pub file: String,
}

/// Copy the faces and list them in `site/index.html`.
pub fn copy(fonts: &Path, site: &Path) -> Result<Vec<Served>, String> {
    let root = fonts.canonicalize().map_err(|e| format!("{}: {e}", fonts.display()))?;
    let manifest = read_capped(&confined(&root, "fonts/manifest.txt")?, MAX_MANIFEST_BYTES)?;
    let manifest = String::from_utf8(manifest).map_err(|_| "fonts/manifest.txt is not UTF-8".to_string())?;
    let page = site.join("index.html");
    let html = std::fs::read_to_string(&page).map_err(|e| format!("{}: {e}", page.display()))?;
    let out = site.join("fonts");
    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    let mut served = Vec::new();
    for (n, line) in manifest.lines().enumerate().map(|(n, l)| (n + 1, l.trim())).filter(|(_, l)| !l.is_empty() && !l.starts_with('#')) {
        let fields: Vec<&str> = line.split(" | ").map(str::trim).collect();
        let [family, style, file, scripts, licence, licence_file, sha256, ..] = fields.as_slice() else {
            return Err(format!("fonts/manifest.txt line {n}: malformed"));
        };
        let listed: Vec<&str> = scripts.split(',').map(str::trim).collect();
        if *style != "Regular"
            || family.contains("Mincho")
            || BARRED_FAMILIES.iter().any(|b| family.starts_with(b))
            || !listed.iter().any(|s| SCRIPTS.contains(s))
        {
            continue;
        }
        if !LICENCES.contains(licence) {
            return Err(format!("fonts/manifest.txt line {n}: {family} is under {licence}, which is not on the allowlist"));
        }
        if !plain(family) || !listed.iter().all(|s| s.len() == 4 && s.chars().all(|c| c.is_ascii_alphabetic())) {
            return Err(format!("fonts/manifest.txt line {n}: unexpected characters in the family or scripts"));
        }
        if sha256.len() != 64 || !sha256.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(format!("fonts/manifest.txt line {n}: no SHA-256"));
        }
        let source = confined(&root, file)?;
        let stem = slug(source.file_stem().and_then(|s| s.to_str()).unwrap_or_default());
        let ext = source.extension().and_then(|s| s.to_str()).unwrap_or_default().to_ascii_lowercase();
        if stem.is_empty() || !matches!(ext.as_str(), "ttf" | "otf" | "ttc") {
            return Err(format!("fonts/manifest.txt line {n}: {file} is not a font file"));
        }
        let name = format!("{stem}-{}.{ext}", sha256.get(..16).unwrap_or_default().to_ascii_lowercase());
        let bytes = read_capped(&source, MAX_FONT_BYTES)?;
        std::fs::write(out.join(&name), bytes).map_err(|e| format!("{name}: {e}"))?;
        let licence_text = read_capped(&confined(&root, licence_file)?, MAX_MANIFEST_BYTES)?;
        std::fs::write(out.join(format!("{stem}-licence.txt")), licence_text).map_err(|e| format!("{stem}-licence.txt: {e}"))?;
        served.push(Served { family: family.to_string(), scripts: listed.join(","), file: name });
    }
    if served.is_empty() {
        return Err("no craft-fonts face for the interface's scripts".into());
    }
    if let Ok(attribution) = confined(&root, "ATTRIBUTION.md") {
        let text = read_capped(&attribution, MAX_MANIFEST_BYTES)?;
        std::fs::write(out.join("ATTRIBUTION.md"), text).map_err(|e| format!("ATTRIBUTION.md: {e}"))?;
    }
    std::fs::write(&page, with_index(&html, &served)).map_err(|e| format!("{}: {e}", page.display()))?;
    Ok(served)
}

/// `html` with its font list replaced by one for `faces`, before `</head>`.
pub fn with_index(html: &str, faces: &[Served]) -> String {
    let open = format!("<script type=\"text/plain\" id=\"{INDEX_ID}\">");
    let mut html = html.to_string();
    if let Some(start) = html.find(&open)
        && let Some(len) = html.get(start..).and_then(|rest| rest.find("</script>"))
    {
        html.replace_range(start..start + len + "</script>".len(), "");
    }
    let mut block = format!("{open}\n");
    for f in faces {
        block.push_str(&format!("{} | Regular | {} | fonts/{}\n", f.family, f.scripts, f.file));
    }
    block.push_str("</script>\n");
    match html.find("</head>") {
        Some(at) => html.insert_str(at, &block),
        None => html.push_str(&block),
    }
    html
}

/// Text safe inside the page and the list: no markup, separators or line breaks.
fn plain(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == ' ' || c == '-' || c == '.')
}

/// A lower-case file-name stem of letters, digits and hyphens.
fn slug(s: &str) -> String {
    s.chars()
        .filter_map(|c| {
            if c.is_ascii_alphanumeric() {
                Some(c.to_ascii_lowercase())
            } else if c == '-' || c == '_' {
                Some('-')
            } else {
                None
            }
        })
        .collect()
}

/// `rel` inside the checkout `root`: relative, without `..`, and still inside after symlinks.
fn confined(root: &Path, rel: &str) -> Result<PathBuf, String> {
    let p = Path::new(rel);
    if p.is_absolute() || p.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
        return Err(format!("{rel}: paths must be relative and stay inside the checkout"));
    }
    let path = root.join(p).canonicalize().map_err(|e| format!("{rel}: {e}"))?;
    if !path.starts_with(root) {
        return Err(format!("{rel}: resolves outside the craft-fonts checkout"));
    }
    Ok(path)
}

/// The regular file `path`, at most `max` bytes.
fn read_capped(path: &Path, max: u64) -> Result<Vec<u8>, String> {
    use std::io::Read as _;
    if !std::fs::metadata(path).is_ok_and(|m| m.is_file()) {
        return Err(format!("{}: not a regular file", path.display()));
    }
    let file = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut bytes = Vec::new();
    file.take(max + 1).read_to_end(&mut bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    if bytes.len() as u64 > max {
        return Err(format!("{}: larger than {max} bytes", path.display()));
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHA: &str = "63111b5b2e07a1b2c3d4e5f60718293a4b5c6d7e8f9011223344556677889900";

    fn checkout(lines: &[String]) -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!("xtask-web-fonts-{}-{}", std::process::id(), lines.len()));
        let _ = std::fs::remove_dir_all(&dir);
        let fonts = dir.join("craft-fonts");
        let site = dir.join("site");
        for sub in ["fonts/noto-sans-arabic", "fonts/noto-sans-cjk-sc", "fonts/shippori"] {
            std::fs::create_dir_all(fonts.join(sub)).unwrap();
        }
        std::fs::create_dir_all(&site).unwrap();
        for f in ["fonts/noto-sans-arabic/NotoSansArabic.ttf", "fonts/noto-sans-cjk-sc/NotoSansCJKsc-Regular.otf", "fonts/shippori/Shippori.ttf"] {
            std::fs::write(fonts.join(f), b"font bytes").unwrap();
        }
        std::fs::write(fonts.join("fonts/noto-sans-arabic/OFL.txt"), b"OFL").unwrap();
        std::fs::write(fonts.join("ATTRIBUTION.md"), b"# fonts").unwrap();
        std::fs::write(fonts.join("fonts/manifest.txt"), lines.join("\n")).unwrap();
        std::fs::write(site.join("index.html"), "<html><head><title>x</title></head><body></body></html>").unwrap();
        (fonts, site)
    }

    fn line(family: &str, style: &str, file: &str, scripts: &str, licence: &str) -> String {
        format!("{family} | {style} | {file} | {scripts} | {licence} | fonts/noto-sans-arabic/OFL.txt | {SHA} | https://example.org")
    }

    #[test]
    fn copies_one_face_per_script_named_by_its_hash_and_lists_it_in_the_page() {
        let (fonts, site) = checkout(&[
            "# comment".into(),
            line("Noto Sans Arabic", "Regular", "fonts/noto-sans-arabic/NotoSansArabic.ttf", "Arab", "OFL-1.1"),
            line("Noto Sans Arabic", "Bold", "fonts/noto-sans-arabic/NotoSansArabic.ttf", "Arab", "OFL-1.1"),
            line("Noto Sans CJK SC", "Regular", "fonts/noto-sans-cjk-sc/NotoSansCJKsc-Regular.otf", "Hans", "OFL-1.1"),
            line("Shippori Mincho", "Regular", "fonts/shippori/Shippori.ttf", "Jpan", "OFL-1.1"),
        ]);
        let served = copy(&fonts, &site).unwrap();
        assert_eq!(
            served,
            [Served { family: "Noto Sans Arabic".into(), scripts: "Arab".into(), file: "notosansarabic-63111b5b2e07a1b2.ttf".into() }]
        );
        assert_eq!(std::fs::read(site.join("fonts/notosansarabic-63111b5b2e07a1b2.ttf")).unwrap(), b"font bytes");
        assert!(site.join("fonts/notosansarabic-licence.txt").is_file() && site.join("fonts/ATTRIBUTION.md").is_file());
        let html = std::fs::read_to_string(site.join("index.html")).unwrap();
        assert!(html.contains("Noto Sans Arabic | Regular | Arab | fonts/notosansarabic-63111b5b2e07a1b2.ttf\n</script>\n</head>"), "{html}");
        // Run again: one list, not two.
        copy(&fonts, &site).unwrap();
        assert_eq!(std::fs::read_to_string(site.join("index.html")).unwrap().matches(INDEX_ID).count(), 1);
    }

    #[test]
    fn refuses_paths_outside_the_checkout_and_licences_off_the_list() {
        let (fonts, site) = checkout(&[line("Noto Sans Arabic", "Regular", "../../etc/passwd", "Arab", "OFL-1.1")]);
        assert!(copy(&fonts, &site).is_err());
        let (fonts, site) =
            checkout(&[line("Noto Sans Arabic", "Regular", "fonts/noto-sans-arabic/NotoSansArabic.ttf", "Arab", "Proprietary"), String::new()]);
        assert!(copy(&fonts, &site).unwrap_err().contains("allowlist"));
    }
}
