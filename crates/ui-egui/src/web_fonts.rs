//! Interface fonts the web build downloads when a language needs them.
//!
//! The web build embeds no fonts (`crates/fonts/build.rs`), and a browser page can't read the
//! fonts installed on the computer. Instead the site serves one face per script next to the app
//! (`cargo xtask web-fonts`) and lists them in the page; the host reads that list at start
//! ([`set_index`]) and gives the app a fetch service ([`crate::Services::fetch`]). When the
//! interface language needs a script none of the loaded faces has, the app asks for that one file
//! ([`wanted`]); the host hands the bytes back ([`deliver`]) and the interface switches language
//! on the next frame. Nothing is downloaded for a language that needs no font of its own, and the
//! files are named by their hash, so the browser keeps them across releases.
//!
//! The same code runs on the desktop, where no host sets an index, so nothing is ever asked for.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};

use draftcraft_fonts::CraftFont;

/// The most faces the list may name (craft-fonts serves about a dozen).
const MAX_ENTRIES: usize = 64;
/// The largest face accepted (CJK faces are 15–20 MB).
const MAX_FONT_BYTES: usize = 96 * 1024 * 1024;

/// One face the site serves.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub family: String,
    pub style: String,
    /// ISO 15924 scripts the face carries, e.g. `"Arab"`.
    pub scripts: Vec<String>,
    /// Its path relative to the page, `fonts/<name>`.
    pub path: String,
}

struct State {
    index: Vec<Entry>,
    /// Faces downloaded so far, kept for the rest of the session (each path once).
    loaded: Vec<&'static CraftFont>,
    loaded_paths: BTreeSet<String>,
    pending: BTreeSet<String>,
    failed: BTreeMap<String, String>,
    /// Failures not yet reported on the status line.
    unreported: Vec<String>,
}

// The browser runs the app on one thread, where the host's fetch callbacks run too. Kept per
// thread, so tests running side by side don't see each other's downloads.
thread_local! {
    static STATE: RefCell<State> = const {
        RefCell::new(State {
            index: Vec::new(),
            loaded: Vec::new(),
            loaded_paths: BTreeSet::new(),
            pending: BTreeSet::new(),
            failed: BTreeMap::new(),
            unreported: Vec::new(),
        })
    };
}

/// Counts the faces loaded (on any thread, so a value never stands for two sets of faces): font
/// tables and coverage checks made before one arrived are redone.
static GENERATION: AtomicU64 = AtomicU64::new(0);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    STATE.with(|state| f(&mut state.borrow_mut()))
}

/// The site's list of faces: one `family | style | scripts | fonts/<file>` line each. Lines that
/// don't have that shape, or name a path outside `fonts/`, are skipped; the list is page text.
pub fn parse_index(text: &str) -> Vec<Entry> {
    text.lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split(" | ").map(str::trim).collect();
            let [family, style, scripts, path] = fields.as_slice() else { return None };
            let name = path.strip_prefix("fonts/")?;
            let name_ok = !name.is_empty()
                && name.len() <= 128
                && !name.starts_with('.')
                && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '.');
            let scripts: Vec<String> = scripts.split(',').map(str::trim).map(str::to_string).collect();
            let scripts_ok = scripts.iter().all(|s| s.len() == 4 && s.chars().all(|c| c.is_ascii_alphabetic()));
            (name_ok && scripts_ok && !family.is_empty() && family.len() <= 64 && !style.is_empty() && style.len() <= 32).then(|| Entry {
                family: family.to_string(),
                style: style.to_string(),
                scripts,
                path: path.to_string(),
            })
        })
        .take(MAX_ENTRIES)
        .collect()
}

/// Take the site's list of faces (the host reads it from the page at start).
pub fn set_index(text: &str) {
    let index = parse_index(text);
    with(|s| s.index = index);
}

/// Whether the site listed any faces: the web build, where fonts are downloaded.
pub fn active() -> bool {
    with(|s| !s.index.is_empty())
}

/// The scripts the interface in `language` needs a face for.
pub fn scripts(language: &str) -> Vec<&'static str> {
    match language {
        "ja" => vec!["Jpan"],
        "zh-TW" => vec!["Hant", "Hans"],
        l if l.starts_with("zh") => vec!["Hans", "Hant"],
        "ko" => vec!["Hang", "Kore"],
        "ar" => vec!["Arab"],
        "ka" => vec!["Geor"],
        "ta" => vec!["Taml"],
        l => crate::theme::ui_script(l).map(|s| vec![s.script]).unwrap_or_default(),
    }
}

/// The listed faces `language` needs, Regular first.
fn entries_for<'a>(index: &'a [Entry], language: &str) -> Vec<&'a Entry> {
    let wanted = scripts(language);
    let mut out: Vec<&Entry> = index.iter().filter(|e| e.scripts.iter().any(|s| wanted.contains(&s.as_str()))).collect();
    out.sort_by_key(|e| e.style != "Regular");
    out
}

/// Whether the site serves a face for `language`'s script.
pub fn listed(language: &str) -> bool {
    with(|s| !entries_for(&s.index, language).is_empty())
}

/// The faces to download now for `language`: listed, and not loaded, on their way or failed.
/// They are marked as on their way, so each is asked for once.
pub fn wanted(language: &str) -> Vec<String> {
    with(|s| {
        let entries = entries_for(&s.index, language);
        // One face is enough once it has arrived or is coming.
        if entries.iter().any(|e| s.loaded_paths.contains(&e.path) || s.pending.contains(&e.path)) {
            return Vec::new();
        }
        let Some(next) = entries.into_iter().find(|e| !s.failed.contains_key(&e.path)) else { return Vec::new() };
        let path = next.path.clone();
        s.pending.insert(path.clone());
        vec![path]
    })
}

/// Whether a face for `language` is on its way.
pub fn loading(language: &str) -> bool {
    with(|s| entries_for(&s.index, language).iter().any(|e| s.pending.contains(&e.path)))
}

/// The bytes of `path`, or why they didn't come. A file that isn't a font, or is larger than
/// [`MAX_FONT_BYTES`], counts as a failure.
pub fn deliver(path: &str, result: Result<Vec<u8>, String>) {
    let checked = result.and_then(|bytes| {
        if bytes.len() > MAX_FONT_BYTES {
            return Err(format!("larger than {MAX_FONT_BYTES} bytes"));
        }
        let bytes = std::sync::Arc::new(bytes);
        if draftcraft_fonts::ttf::faces(&bytes).is_empty() {
            return Err("not a font file".into());
        }
        Ok(bytes)
    });
    with(|s| {
        if !s.pending.remove(path) {
            return;
        }
        let entry = s.index.iter().find(|e| e.path == path).cloned();
        match (checked, entry) {
            (Ok(bytes), Some(entry)) => {
                // Kept for the rest of the session: egui and the coverage checks borrow it as the
                // embedded faces are borrowed. Each path loads once, so this is bounded by the list.
                let bytes: &'static [u8] = Box::leak(std::sync::Arc::unwrap_or_clone(bytes).into_boxed_slice());
                let scripts: Vec<&'static str> = entry.scripts.iter().map(|sc| &*Box::leak(sc.clone().into_boxed_str())).collect();
                let face: &'static CraftFont = Box::leak(Box::new(CraftFont {
                    family: Box::leak(entry.family.into_boxed_str()),
                    style: Box::leak(entry.style.into_boxed_str()),
                    scripts: Box::leak(scripts.into_boxed_slice()),
                    bytes,
                }));
                // Drawing text gets it too, as a fallback for the characters its own font lacks
                // (the desktop finds installed fonts for that; the web build has only these).
                draftcraft_fonts::ttf::register(&face.stem(), bytes.to_vec());
                s.loaded.push(face);
                s.loaded_paths.insert(path.to_string());
                GENERATION.fetch_add(1, Ordering::Relaxed);
            }
            (Err(error), _) => {
                s.failed.insert(path.to_string(), error);
                s.unreported.push(path.to_string());
            }
            (Ok(_), None) => {
                s.failed.insert(path.to_string(), "not in the font list".into());
            }
        }
    })
}

/// The faces downloaded so far.
pub fn faces() -> Vec<&'static CraftFont> {
    with(|s| s.loaded.clone())
}

/// Changes whenever a face arrives.
pub fn generation() -> u64 {
    GENERATION.load(Ordering::Relaxed)
}

/// Failed downloads not reported yet, with why: each once.
pub fn take_failures() -> Vec<(String, String)> {
    with(|s| {
        let paths = std::mem::take(&mut s.unreported);
        paths.into_iter().map(|p| (s.failed.get(&p).cloned().unwrap_or_default(), p)).map(|(e, p)| (p, e)).collect()
    })
}

/// Forget everything (tests share the one state).
#[cfg(test)]
pub(crate) fn reset() {
    with(|s| {
        s.index.clear();
        s.loaded.clear();
        s.loaded_paths.clear();
        s.pending.clear();
        s.failed.clear();
        s.unreported.clear();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const INDEX: &str = "\
Noto Sans Arabic | Regular | Arab | fonts/notosansarabic-63111b5b2e074dd4.ttf
Noto Sans Hebrew | Regular | Hebr | fonts/notosanshebrew-regular-671951828bd5c95d.ttf
Evil | Regular | Arab | fonts/../../secret
Evil | Regular | Arab | https://example.org/x.ttf
Evil | Regular | <scr | fonts/x.ttf
not a line
";

    #[test]
    fn the_list_keeps_only_faces_under_fonts() {
        let index = parse_index(INDEX);
        assert_eq!(index.len(), 2, "{index:?}");
        assert_eq!(index.first().map(|e| e.path.as_str()), Some("fonts/notosansarabic-63111b5b2e074dd4.ttf"));
        assert_eq!(index.first().map(|e| e.scripts.clone()), Some(vec!["Arab".to_string()]));
        let long: String = (0..500).map(|i| format!("F | Regular | Arab | fonts/f{i}.ttf\n")).collect();
        assert_eq!(parse_index(&long).len(), MAX_ENTRIES);
    }

    #[test]
    fn a_language_asks_once_for_its_script_and_nothing_else() {
        reset();
        assert!(!active() && wanted("ar").is_empty(), "no list, no downloads (the desktop)");
        set_index(INDEX);
        assert!(active() && listed("ar") && listed("fa") && listed("he") && !listed("th"));
        assert!(wanted("en").is_empty() && wanted("fr").is_empty(), "Latin languages need no font");
        assert_eq!(wanted("ar"), ["fonts/notosansarabic-63111b5b2e074dd4.ttf"]);
        assert!(wanted("ar").is_empty() && wanted("fa").is_empty(), "asked once, shared by the script");
        assert!(loading("ar") && loading("ur") && !loading("he"));
        reset();
    }

    #[test]
    fn a_bad_download_is_reported_once_and_not_asked_for_again() {
        reset();
        set_index(INDEX);
        let path = wanted("he").into_iter().next().unwrap_or_default();
        deliver(&path, Ok(b"<html>not found</html>".to_vec()));
        assert!(faces().is_empty(), "nothing loaded");
        assert!(faces().is_empty() && !loading("he"));
        let failures = take_failures();
        assert_eq!(failures.len(), 1);
        assert!(failures.first().is_some_and(|(p, e)| *p == path && e.contains("not a font")), "{failures:?}");
        assert!(take_failures().is_empty(), "reported once");
        assert!(wanted("he").is_empty(), "a failed face isn't asked for again");
        // A late answer for something never asked for is ignored.
        deliver("fonts/unknown.ttf", Err("404".into()));
        assert!(take_failures().is_empty());
        reset();
    }

    #[test]
    fn a_font_that_arrives_is_kept_and_bumps_the_generation() {
        reset();
        set_index(INDEX);
        let before = generation();
        let path = wanted("ar").into_iter().next().unwrap_or_default();
        // Any real font stands in for the download: egui's own bundled face.
        let bytes = egui::FontDefinitions::default().font_data.get("Hack").map(|d| (*d.font).as_ref().to_vec()).unwrap_or_default();
        deliver(&path, Ok(bytes));
        assert!(generation() > before);
        let faces = faces();
        assert_eq!(faces.len(), 1);
        assert!(faces.first().is_some_and(|f| f.family == "Noto Sans Arabic" && f.scripts == ["Arab"] && f.style == "Regular"));
        assert!(!loading("ar") && wanted("ar").is_empty(), "loaded: not asked for again");
        reset();
    }
}
