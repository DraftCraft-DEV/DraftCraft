//! The system clipboard: Cut/Copy/Paste key presses, and a drawing clipboard mirrored for paste
//! into another DraftCraft window.
//!
//! egui turns Cmd/Ctrl+C, X and V into `Copy`, `Cut` and `Paste(text)` events instead of key
//! presses, so the clipboard shortcuts are read from those. On platforms where the host does not
//! own the OS pasteboard, a copy also puts DXF text there so `Paste` still fires. On macOS the
//! host publishes a DWG (and genuine TEXT/MTEXT words, never DXF) itself; `copy_text` would
//! replace those types and AutoCAD LT would paste the DXF as MText.

use std::hash::{DefaultHasher, Hash, Hasher};

use draftcraft_engine::cmd::clipboard;

use crate::CadApp;

/// egui memory: the clipboard copy last mirrored, and the hash of the text it became.
fn serial_id() -> egui::Id {
    egui::Id::unique("cc_clipboard_serial")
}
fn text_id() -> egui::Id {
    egui::Id::unique("cc_clipboard_text")
}

/// Line endings normalised (pasted text arrives with `\n`), so our own text is recognised.
fn hash(text: &str) -> u64 {
    let mut h = DefaultHasher::new();
    text.replace("\r\n", "\n").hash(&mut h);
    h.finish()
}

/// Put a new copy (COPYCLIP, CUTCLIP, COPYBASE from anywhere) on the system clipboard, once.
pub fn mirror(app: &CadApp, ctx: &egui::Context) {
    let Some(src) = &app.session.clipboard_source else { return };
    if src.uid.is_none() || ctx.data(|d| d.get_temp::<u64>(serial_id())) == Some(src.serial) {
        return;
    }
    ctx.data_mut(|d| d.insert_temp(serial_id(), src.serial));
    if let Some(text) = clipboard::system_text(&app.session) {
        ctx.data_mut(|d| d.insert_temp(text_id(), hash(&text)));
        // On macOS the host pasteboard already holds the DWG (and any genuine plain text).
        // egui's copy_text replaces the general pasteboard with this DXF only.
        #[cfg(not(target_os = "macos"))]
        ctx.copy_text(text);
    }
}

/// The commands the Cut/Copy/Paste events of this frame ask for. Pasted DXF text that isn't our
/// own last copy (another DraftCraft's) becomes the clipboard first.
pub fn shortcut_commands(app: &mut CadApp, ctx: &egui::Context) -> Vec<&'static str> {
    let (events, shift) = ctx.input(|i| {
        let ev: Vec<egui::Event> =
            i.events.iter().filter(|e| matches!(e, egui::Event::Copy | egui::Event::Cut | egui::Event::Paste(_))).cloned().collect();
        (ev, i.modifiers.shift)
    });
    let mut out = Vec::new();
    for e in events {
        match e {
            egui::Event::Copy => out.push(if shift { "copybase" } else { "copyclip" }),
            egui::Event::Cut => out.push("cutclip"),
            egui::Event::Paste(text) => {
                let h = hash(&text);
                let ours = app.session.clipboard_source.as_ref().is_some_and(|c| c.uid.is_some()) && !app.session.clipboard.is_empty();
                // Prefer the in-app copy, then a drawing offer on the host pasteboard, then DXF
                // or plain text. Never let visible words replace a drawing payload with MText.
                if !ours
                    && ctx.data(|d| d.get_temp::<u64>(text_id())) != Some(h)
                    && (clipboard::prepare_system_paste(&mut app.session)
                        || clipboard::load_system_text(&mut app.session, &text)
                        || clipboard::load_plain_mtext(&mut app.session, &text))
                {
                    ctx.data_mut(|d| d.insert_temp(text_id(), h));
                }
                out.push(if shift { "pasteblock" } else { "pasteclip" });
            }
            _ => {}
        }
    }
    out
}
