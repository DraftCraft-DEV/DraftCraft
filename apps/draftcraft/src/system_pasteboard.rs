//! Host system clipboard integration (macOS pasteboard).
//!
//! - Read: recognise AutoCAD LT's public pasteboard types and DWG/DXF/text payloads, returning
//!   a SystemPaste offer to the engine on demand. `com.autodesk.autocad.drawing` may be raw DWG
//!   bytes or (as LT 2026 for Mac writes it) a UTF-32LE path to a temp `A$C*.DWG`, padded with
//!   NUL wchars; that path is followed when the file looks like a drawing. File-URL and
//!   filenames types are followed the same way.
//! - Write: when the in-app clipboard updates, write a temporary WBLOCK-like DWG at
//!   `/tmp/A$C<8 hex>.DWG` (AC1032) and publish `com.autodesk.autocad.drawing` as a UTF-32LE
//!   path with NUL padding, plus the same path on `public.utf8-plain-text` and
//!   `public.utf16-plain-text`. Raw DWG bytes are never put under the drawing type: LT treats
//!   that type as a wchar path, and raw bytes have crashed LT for Mac. If the DWG cannot be
//!   written or the path payload is not well-formed, nothing drawing-related is published.
//!
//! Clean-room: the path-payload shape comes from a read-only dump of types and sizes (and the
//! drawing-type bytes as a path) after a user-level copy in LT, together with public Autodesk
//! write-ups (Kean Walmsley, Adam Nagy) that the native clipboard data starts with a wchar path
//! to a temp `A$C*.DWG`. No Autodesk code is disassembled and crash-log internals are not used.

use std::path::{Path, PathBuf};

// Shared helpers for selection logic, testable headlessly.
#[cfg(any(test, target_os = "macos"))]
fn sp_looks_like_dwg(bytes: &[u8]) -> bool {
    bytes.len() >= 4 && &bytes[0..2] == b"AC"
}

#[cfg(any(test, target_os = "macos"))]
fn sp_looks_like_dxf(bytes: &[u8]) -> bool {
    if bytes.starts_with(b"AutoCAD Binary DXF") {
        return true;
    }
    let Ok(s) = std::str::from_utf8(bytes) else {
        return false;
    };
    let n = s.trim_start_matches('\u{feff}').replace("\r\n", "\n").replace('\r', "\n");
    let mut lines = n.lines();
    let first = lines.next().map(str::trim);
    let second = lines.next().map(str::trim);
    first == Some("0") && second == Some("SECTION")
}

#[cfg(any(test, target_os = "macos"))]
fn sp_is_cad_drawing_type(name: &str) -> bool {
    let n = name.trim().to_ascii_lowercase();
    n == "com.autodesk.autocad.drawing"
        || n.starts_with("autocad.r")
        || n == "cf_idrop.dwg"
        || n == "embedded object"
        || n == "embed source"
        || n == "native"
}

#[cfg(any(test, target_os = "macos"))]
fn sp_is_file_type(name: &str) -> bool {
    let n = name.trim().to_ascii_lowercase();
    n == "public.file-url"
        || n == "nspasteboardtypefileurl"
        || n == "nsfilenamespboardtype"
        || n == "nspasteboardtypeurl"
        || n == "apple url pasteboard type"
        || n.contains("fileurl")
        || n.contains("filenames")
}

#[cfg(any(test, target_os = "macos"))]
fn sp_is_text_type(name: &str) -> bool {
    let n = name.trim().to_ascii_lowercase();
    n == "public.utf8-plain-text" || n == "nspasteboardtypestring" || n == "nspasteboardtypertf" || n == "public.rtf"
}

#[cfg(any(test, target_os = "macos"))]
fn sp_is_cad_path(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "dwg" | "dxf"))
}

/// Percent-decode a path or file URL (no extra crate).
#[cfg(any(test, target_os = "macos"))]
fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(b) = u8::from_str_radix(std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or(""), 16) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_string())
}

#[cfg(any(test, target_os = "macos"))]
fn path_from_url_or_path(s: &str) -> Option<PathBuf> {
    let s = s.trim().trim_end_matches('\0');
    if s.is_empty() {
        return None;
    }
    if let Some(rest) = s.strip_prefix("file:") {
        // file:///path or file://localhost/path
        let rest = rest.trim_start_matches("//localhost").trim_start_matches("//");
        let decoded = percent_decode(rest);
        let path = PathBuf::from(&decoded);
        return path.is_absolute().then_some(path);
    }
    if s.starts_with('/') {
        return Some(PathBuf::from(s));
    }
    None
}

/// Minimum size of LT's observed `com.autodesk.autocad.drawing` path payload (20 path chars
/// plus 4 NUL wchars = 96 bytes).
const DRAWING_PATH_MIN_BYTES: usize = 96;
/// Pad the path payload to a multiple of this many bytes (32 matches the 96-byte sample:
/// 20 chars + one NUL is 84 bytes, rounded up to 96).
const DRAWING_PATH_ALIGN: usize = 32;

/// Encode a filesystem path as LT for Mac's `com.autodesk.autocad.drawing` payload: UTF-32LE
/// code units of the path, at least one NUL wchar, then NUL padding to a multiple of 32 bytes
/// and not shorter than 96 bytes. A copy of `/tmp/A$C209bbc08.DWG` in LT 2026 was 96 bytes.
fn encode_drawing_path(path: &str) -> Vec<u8> {
    let mut units: Vec<u32> = path.chars().map(|c| c as u32).collect();
    units.push(0);
    let min_units = (DRAWING_PATH_MIN_BYTES / 4).max((DRAWING_PATH_ALIGN + 3) / 4);
    let align_units = DRAWING_PATH_ALIGN / 4;
    while units.len() < min_units || units.len() % align_units != 0 {
        units.push(0);
    }
    let mut out = Vec::with_capacity(units.len() * 4);
    for u in units {
        out.extend_from_slice(&u.to_le_bytes());
    }
    out
}

/// Decode a UTF-32LE path payload under `com.autodesk.autocad.drawing`. `None` for raw DWG/DXF
/// bytes, misaligned data, or a string that is not an absolute CAD path.
fn decode_drawing_path(bytes: &[u8]) -> Option<String> {
    if bytes.len() < 8 || !bytes.len().is_multiple_of(4) {
        return None;
    }
    if sp_looks_like_dwg(bytes) || sp_looks_like_dxf(bytes) {
        return None;
    }
    let mut units = Vec::with_capacity(bytes.len() / 4);
    for c in bytes.chunks_exact(4) {
        units.push(u32::from_le_bytes([c[0], c[1], c[2], c[3]]));
    }
    let end = units.iter().position(|&u| u == 0)?;
    if end == 0 || !units[end..].iter().all(|&u| u == 0) {
        return None;
    }
    let chars: Option<Vec<char>> = units[..end].iter().copied().map(char::from_u32).collect();
    let s: String = chars?.into_iter().collect();
    let path = PathBuf::from(&s);
    (s.starts_with('/') && sp_is_cad_path(&path)).then_some(s)
}

/// The path encoded, then decoded, is the same absolute CAD path, and is not raw DWG bytes.
fn drawing_path_payload_is_well_formed(path: &str, bytes: &[u8]) -> bool {
    !sp_looks_like_dwg(bytes) && decode_drawing_path(bytes).as_deref() == Some(path)
}

fn encode_utf16le(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.encode_utf16().count() * 2);
    for u in s.encode_utf16() {
        out.extend_from_slice(&u.to_le_bytes());
    }
    out
}

/// Paths named by a file-URL or filenames pasteboard item (URL / path text, or a tiny XML plist).
#[cfg(any(test, target_os = "macos"))]
fn paths_from_item(name: &str, bytes: &[u8]) -> Vec<PathBuf> {
    let text = String::from_utf8_lossy(bytes);
    let text = text.trim_end_matches('\0');
    let mut out = Vec::new();
    if let Some(p) = path_from_url_or_path(text) {
        out.push(p);
    }
    if sp_is_file_type(name) || text.contains("<plist") || text.contains("<string>") {
        for cap in text.split("<string>").skip(1) {
            if let Some(inner) = cap.split("</string>").next() {
                if let Some(p) = path_from_url_or_path(inner.trim()) {
                    if !out.contains(&p) {
                        out.push(p);
                    }
                }
            }
        }
    }
    out
}

/// If this item names a CAD file on disk, return that file's bytes.
#[cfg(any(test, target_os = "macos"))]
/// An absolute CAD path carried as UTF-32LE (LT's drawing type), UTF-8, or UTF-16LE.
fn path_from_payload_bytes(bytes: &[u8]) -> Option<PathBuf> {
    if let Some(s) = decode_drawing_path(bytes) {
        return Some(PathBuf::from(s));
    }
    if let Ok(s) = std::str::from_utf8(bytes) {
        if let Some(p) = path_from_url_or_path(s) {
            return Some(p);
        }
    }
    if bytes.len() >= 4 && bytes.len().is_multiple_of(2) && !sp_looks_like_dwg(bytes) && !sp_looks_like_dxf(bytes) {
        let units: Vec<u16> = bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
        if end > 0 {
            if let Ok(s) = String::from_utf16(&units[..end]) {
                return path_from_url_or_path(&s);
            }
        }
    }
    None
}

fn follow_cad_path(name: &str, bytes: &[u8]) -> Option<Vec<u8>> {
    let mut paths = Vec::new();
    if let Some(p) = path_from_payload_bytes(bytes) {
        paths.push(p);
    }
    if sp_is_file_type(name) || String::from_utf8_lossy(bytes).trim_start().starts_with("file:") {
        for p in paths_from_item(name, bytes) {
            if !paths.contains(&p) {
                paths.push(p);
            }
        }
    }
    if paths.is_empty() {
        return None;
    }
    for path in paths {
        if !sp_is_cad_path(&path) {
            continue;
        }
        let Ok(file) = std::fs::read(&path) else { continue };
        if sp_looks_like_dwg(&file) || sp_looks_like_dxf(&file) {
            return Some(file);
        }
    }
    None
}

#[cfg(any(test, target_os = "macos"))]
fn resolve_items(items: &[(String, Vec<u8>)]) -> Vec<(String, Vec<u8>)> {
    items
        .iter()
        .map(|(name, bytes)| match follow_cad_path(name, bytes) {
            Some(file) => (name.clone(), file),
            None => (name.clone(), bytes.clone()),
        })
        .collect()
}

#[cfg(any(test, target_os = "macos"))]
fn choose_system_paste(items: &[(String, Vec<u8>)]) -> Option<draftcraft_engine::cmd::clipboard::SystemPaste> {
    use draftcraft_engine::cmd::clipboard::SystemPaste;
    let items = resolve_items(items);
    for (name, bytes) in &items {
        if sp_is_cad_drawing_type(name) || sp_is_file_type(name) {
            if sp_looks_like_dwg(bytes) {
                return Some(SystemPaste::Drawing { bytes: bytes.clone(), name: "clipboard.dwg".into() });
            }
            if sp_looks_like_dxf(bytes) {
                return Some(SystemPaste::Drawing { bytes: bytes.clone(), name: "clipboard.dxf".into() });
            }
        }
    }
    for (_, bytes) in &items {
        if sp_looks_like_dwg(bytes) {
            return Some(SystemPaste::Drawing { bytes: bytes.clone(), name: "clipboard.dwg".into() });
        }
    }
    for (_, bytes) in &items {
        if sp_looks_like_dxf(bytes) {
            return Some(SystemPaste::Drawing { bytes: bytes.clone(), name: "clipboard.dxf".into() });
        }
    }
    for (name, bytes) in &items {
        if sp_is_text_type(name) {
            if let Ok(s) = String::from_utf8(bytes.clone()) {
                return Some(SystemPaste::Text(s));
            }
        }
    }
    for (_, bytes) in &items {
        if let Ok(s) = String::from_utf8(bytes.clone()) {
            return Some(SystemPaste::Text(s));
        }
    }
    None
}

/// Whether a clipboard is published to the system pasteboard: a new copy (serial not yet
/// published) from an open drawing. A clipboard read from the pasteboard (no source drawing) is
/// not published back over the other app's copy.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn wants_publish(uid: Option<u64>, serial: u64, last_published: Option<u64>) -> bool {
    uid.is_some() && last_published != Some(serial)
}

#[cfg(target_os = "macos")]
mod mac {
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicU32, Ordering};

    use draftcraft_engine::cmd::clipboard::{SystemPaste, system_drawing};
    use objc2_app_kit::NSPasteboard;
    use objc2_foundation::{NSArray, NSData, NSString};

    struct Cache {
        change: isize,
        value: Option<SystemPaste>,
    }
    static CACHE: Mutex<Option<Cache>> = Mutex::new(None);
    static LAST_PUBLISHED: Mutex<Option<u64>> = Mutex::new(None);
    /// The general pasteboard's change count right after our last publish; while it is unchanged
    /// the pasteboard still holds our own copy.
    static PUBLISHED_CHANGE: Mutex<Option<isize>> = Mutex::new(None);
    static TEMP_DWG: Mutex<Option<PathBuf>> = Mutex::new(None);
    static TEMP_SEQ: AtomicU32 = AtomicU32::new(1);

    pub fn install() {
        draftcraft_engine::cmd::clipboard::set_system_paste(read_general);
        draftcraft_engine::cmd::clipboard::set_system_owns(owns_general);
    }

    fn owns_general() -> bool {
        let change = NSPasteboard::generalPasteboard().changeCount();
        PUBLISHED_CHANGE.lock().ok().and_then(|g| *g).is_some_and(|c| c == change)
    }

    fn read_general() -> Option<SystemPaste> {
        inspect(&NSPasteboard::generalPasteboard())
    }

    fn inspect(pb: &NSPasteboard) -> Option<SystemPaste> {
        let change = pb.changeCount();
        if let Ok(guard) = CACHE.lock()
            && let Some(c) = guard.as_ref()
            && c.change == change
        {
            return c.value.clone();
        }
        let types = pb.types()?;
        let mut items: Vec<(String, Vec<u8>)> = Vec::new();
        for typ in types.iter() {
            let name = typ.to_string();
            let mut bytes = pb.dataForType(&typ).map(|d| d.to_vec()).unwrap_or_default();
            if bytes.is_empty() {
                if let Some(s) = pb.stringForType(&typ) {
                    bytes = s.to_string().into_bytes();
                }
            }
            if let Some(more) = paths_from_filenames(pb, &typ, &name) {
                bytes = more;
            }
            items.push((name, bytes));
        }
        let value = super::choose_system_paste(&items);
        if let Ok(mut guard) = CACHE.lock() {
            *guard = Some(Cache { change, value: value.clone() });
        }
        value
    }

    fn paths_from_filenames(pb: &NSPasteboard, typ: &NSString, name: &str) -> Option<Vec<u8>> {
        if !super::sp_is_file_type(name) {
            return None;
        }
        // Prefer a path we can follow; property lists are used for NSFilenamesPboardType.
        if let Some(s) = pb.stringForType(typ) {
            let b = s.to_string().into_bytes();
            if super::follow_cad_path(name, &b).is_some() {
                return Some(b);
            }
        }
        let obj = pb.propertyListForType(typ)?;
        if let Ok(arr) = obj.downcast::<NSArray>() {
            for item in arr.iter() {
                let path = item.downcast::<NSString>().ok()?.to_string();
                let bytes = path.into_bytes();
                if super::follow_cad_path("nsfilenamespboardtype", &bytes).is_some() {
                    return Some(bytes);
                }
            }
        }
        None
    }

    fn write_clipboard_dwg(d: &draftcraft_engine::doc::Drawing) -> Option<Vec<u8>> {
        // AC1032 (2018): the writer's default, and a version AutoCAD LT 2026 opens.
        let opts = draftcraft_io::SaveOptions { version: Some(draftcraft_io::Version::R2018), binary: false };
        let bytes = draftcraft_io::write_with(d, "clipboard.dwg", &opts).ok()?;
        super::sp_looks_like_dwg(&bytes).then_some(bytes)
    }

    fn write_temp_dwg(bytes: &[u8]) -> Option<PathBuf> {
        // Same shape LT 2026 writes: /tmp/A$C + 8 lowercase hex + .DWG (20 characters).
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos() as u32;
        let id = nanos.wrapping_mul(0x9E37_79B9).wrapping_add(seq);
        let path = PathBuf::from("/tmp").join(format!("A$C{id:08x}.DWG"));
        std::fs::write(&path, bytes).ok()?;
        let on_disk = std::fs::read(&path).ok()?;
        if !super::sp_looks_like_dwg(&on_disk) {
            let _ = std::fs::remove_file(&path);
            return None;
        }
        if let Ok(mut guard) = TEMP_DWG.lock() {
            if let Some(old) = guard.replace(path.clone()) {
                let _ = std::fs::remove_file(old);
            }
        }
        Some(path)
    }

    fn publish_drawing_path(pb: &NSPasteboard, path: &Path) -> bool {
        let path_str = path.to_string_lossy();
        // Publish the path we wrote (`/tmp/A$C….DWG`), not a canonicalized /private/tmp form.
        let payload = super::encode_drawing_path(&path_str);
        if !super::drawing_path_payload_is_well_formed(&path_str, &payload) {
            return false;
        }
        let typ = NSString::from_str("com.autodesk.autocad.drawing");
        let data = NSData::with_bytes(&payload);
        if !pb.setData_forType(Some(&data), &typ) {
            return false;
        }
        // LT's own fallback: the same path as plain text (UTF-8 and UTF-16LE, no BOM or NUL).
        let typ = NSString::from_str("public.utf8-plain-text");
        let data = NSData::with_bytes(path_str.as_bytes());
        let _ = pb.setData_forType(Some(&data), &typ);
        let typ = NSString::from_str("public.utf16-plain-text");
        let data = NSData::with_bytes(&super::encode_utf16le(&path_str));
        let _ = pb.setData_forType(Some(&data), &typ);
        true
    }

    /// Publish the current DraftCraft clipboard to the macOS pasteboard (temp DWG + wchar path).
    /// A clipboard taken from the pasteboard (no source drawing) is not published back.
    pub fn mirror_if_new(session: &draftcraft_engine::Session) {
        let Some(src) = &session.clipboard_source else { return };
        let serial = src.serial;
        let Ok(mut last) = LAST_PUBLISHED.lock() else { return };
        if !super::wants_publish(src.uid, serial, *last) {
            return;
        }
        *last = Some(serial);
        let pb = NSPasteboard::generalPasteboard();
        pb.clearContents();
        let published = if let Some(d) = system_drawing(session)
            && let Some(bytes) = write_clipboard_dwg(&d)
            && let Some(path) = write_temp_dwg(&bytes)
        {
            if publish_drawing_path(&pb, &path) {
                true
            } else {
                let _ = std::fs::remove_file(&path);
                false
            }
        } else {
            false
        };
        if !published {
            // DWG write or payload check failed: publish nothing drawing-related.
            let typ = NSString::from_str("com.autodesk.autocad.drawing");
            let _ = pb.setData_forType(None, &typ);
            let typ = NSString::from_str("public.utf8-plain-text");
            let _ = pb.setData_forType(None, &typ);
            let typ = NSString::from_str("public.utf16-plain-text");
            let _ = pb.setData_forType(None, &typ);
        }
        // Our own write bumps the change count: remember it, so a paste knows the pasteboard is
        // still ours, and forget the cached read so the next foreign copy is re-read.
        if let Ok(mut guard) = PUBLISHED_CHANGE.lock() {
            *guard = published.then(|| pb.changeCount());
        }
        if let Ok(mut guard) = CACHE.lock() {
            *guard = None;
        }
    }
}

#[cfg(target_os = "macos")]
pub use mac::install;

#[cfg(target_os = "macos")]
pub fn mirror_if_new(session: &draftcraft_engine::Session) {
    mac::mirror_if_new(session);
}

#[cfg(not(target_os = "macos"))]
#[allow(dead_code)] // compiled in tests on other OSes so the chooser tests can run
pub fn install() {}

#[cfg(not(target_os = "macos"))]
#[allow(dead_code)]
pub fn mirror_if_new(_session: &draftcraft_engine::Session) {}

#[cfg(test)]
mod tests {
    #[test]
    fn only_a_new_copy_from_a_drawing_is_published() {
        assert!(super::wants_publish(Some(1), 3, Some(2)));
        assert!(super::wants_publish(Some(1), 1, None));
        assert!(!super::wants_publish(Some(1), 3, Some(3)), "each copy once");
        assert!(!super::wants_publish(None, 4, Some(3)), "a clipboard pasted from LT is not republished");
    }

    use super::*;
    use draftcraft_engine::cmd::clipboard::SystemPaste;

    #[test]
    fn chooser_prefers_cad_type_and_detects_magic() {
        // DWG bytes with an AC10xx header
        let dwg = b"AC1027\x00rest".to_vec();
        let text = b"0\nSECTION\n2\nHEADER\n0\nENDSEC\n0\nEOF\n".to_vec();
        // Prefer explicit DWG type first
        let items = vec![("public.utf8-plain-text".into(), text.clone()), ("com.autodesk.autocad.drawing".into(), dwg.clone())];
        let p = choose_system_paste(&items).expect("offer");
        match p {
            SystemPaste::Drawing { name, bytes } => {
                assert_eq!(name, "clipboard.dwg");
                assert_eq!(bytes, dwg);
            }
            _ => panic!("expected Drawing"),
        }
        // Magic fallback DWG
        let items = vec![("other/type".into(), dwg.clone())];
        assert!(matches!(choose_system_paste(&items), Some(SystemPaste::Drawing { .. })));
        // Magic fallback DXF
        let items = vec![("other/type".into(), text.clone())];
        assert!(matches!(choose_system_paste(&items), Some(SystemPaste::Drawing { name, .. }) if name.ends_with(".dxf")));
        // Padded CRLF DXF (as some writers emit)
        let crlf = b"  0\r\nSECTION\r\n  2\r\nHEADER\r\n".to_vec();
        let items = vec![("public.utf8-plain-text".into(), crlf)];
        assert!(matches!(choose_system_paste(&items), Some(SystemPaste::Drawing { name, .. }) if name.ends_with(".dxf")));
        // Text fallback when nothing else fits
        let plain = b"Hello".to_vec();
        let items = vec![("public.utf8-plain-text".into(), plain.clone())];
        assert!(matches!(choose_system_paste(&items), Some(SystemPaste::Text(t)) if t == "Hello"));
    }

    #[test]
    fn chooser_follows_a_file_url_to_a_dwg() {
        let dir = std::env::temp_dir();
        let path = dir.join("A$C0000TEST.DWG");
        let dwg = b"AC1027\x00from-file";
        std::fs::write(&path, dwg).unwrap();
        let url = format!("file://{}", path.display());
        let items = vec![("public.file-url".into(), url.into_bytes()), ("public.utf8-plain-text".into(), b"ignore me".to_vec())];
        let p = choose_system_paste(&items).expect("offer");
        match p {
            SystemPaste::Drawing { name, bytes } => {
                assert_eq!(name, "clipboard.dwg");
                assert_eq!(bytes, dwg);
            }
            _ => panic!("expected Drawing from file URL"),
        }
        let plist = format!(r#"<?xml version="1.0"?><plist><array><string>{}</string></array></plist>"#, path.display());
        let items = vec![("NSFilenamesPboardType".into(), plist.into_bytes())];
        assert!(matches!(choose_system_paste(&items), Some(SystemPaste::Drawing { bytes, .. }) if bytes == dwg));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn drawing_uti_payload_is_utf32le_path_padded_like_lt() {
        let path = "/tmp/A$C209bbc08.DWG";
        assert_eq!(path.chars().count(), 20);
        let bytes = encode_drawing_path(path);
        assert_eq!(bytes.len(), 96, "20 path chars + 4 NUL wchars");
        assert_eq!(&bytes[..4], &0x2F_u32.to_le_bytes());
        assert!(bytes[20 * 4..].iter().all(|&b| b == 0), "terminator and padding are NUL");
        assert_eq!(decode_drawing_path(&bytes).as_deref(), Some(path));
        assert!(drawing_path_payload_is_well_formed(path, &bytes));
        assert_eq!(encode_utf16le(path).len(), 40, "LT's public.utf16-plain-text was 40 bytes, no BOM or NUL");
        assert_eq!(path.len(), 20, "LT's public.utf8-plain-text was 20 bytes");
        // Raw DWG bytes must not be mistaken for a path (that shape crashed LT).
        assert_eq!(decode_drawing_path(b"AC1032\x00and-some-more-bytes"), None);
        assert!(!sp_looks_like_dwg(&bytes));
    }

    #[test]
    fn chooser_follows_utf32le_path_on_autocad_drawing_type() {
        let dir = std::env::temp_dir();
        let path = dir.join("A$C0000WCHR.DWG");
        let dwg = b"AC1032\x00from-wchar-path";
        std::fs::write(&path, dwg).unwrap();
        let path_str = path.to_str().unwrap().to_string();
        let payload = encode_drawing_path(&path_str);
        assert_eq!(payload.len() % 32, 0);
        assert!(payload.len() >= 96);
        assert_eq!(decode_drawing_path(&payload).as_deref(), Some(path_str.as_str()));
        let items = vec![("com.autodesk.autocad.drawing".into(), payload), ("public.utf8-plain-text".into(), path_str.as_bytes().to_vec())];
        let p = choose_system_paste(&items).expect("offer");
        match p {
            SystemPaste::Drawing { name, bytes } => {
                assert_eq!(name, "clipboard.dwg");
                assert_eq!(bytes, dwg);
            }
            other => panic!("expected Drawing from wchar path, got {other:?}"),
        }
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn chooser_follows_a_plain_text_path_to_a_dwg_instead_of_pasting_the_path() {
        let dir = std::env::temp_dir();
        let path = dir.join("A$C0000PATH.DWG");
        let dwg = b"AC1032\x00plain-text-path";
        std::fs::write(&path, dwg).unwrap();
        let path_str = path.to_str().unwrap().to_string();
        let items = vec![("public.utf8-plain-text".into(), path_str.as_bytes().to_vec())];
        let p = choose_system_paste(&items).expect("offer");
        match p {
            SystemPaste::Drawing { name, bytes } => {
                assert_eq!(name, "clipboard.dwg");
                assert_eq!(bytes, dwg);
            }
            other => panic!("expected Drawing from utf8 path, got {other:?}"),
        }
        let _ = std::fs::remove_file(path);
    }
}
