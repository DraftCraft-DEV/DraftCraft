//! The interface fonts the site serves next to the app (`cargo xtask web-fonts`): the page lists
//! them in a `<script type="text/plain" id="draftcraft-web-fonts">` block, read once at start, and
//! the app downloads one only when the interface language needs it
//! (`draftcraft_ui_egui::web_fonts`). The `.wasm` embeds none.

use wasm_bindgen::JsCast as _;
use wasm_bindgen_futures::JsFuture;
use web_sys::js_sys;

/// The id of the page's font list (`xtask/src/web_fonts.rs` writes it).
const INDEX_ID: &str = "draftcraft-web-fonts";

/// Hand the page's font list to the app. A page without one (a local `trunk serve`, an
/// embedding page) lists nothing, and every language that needs a font stays in English.
pub fn read_index() {
    let text = web_sys::window().and_then(|w| w.document()).and_then(|d| d.get_element_by_id(INDEX_ID)).and_then(|e| e.text_content());
    if let Some(text) = text {
        draftcraft_ui_egui::web_fonts::set_index(&text);
    }
}

/// [`draftcraft_ui_egui::Services::fetch`]: download `path` (relative to the page) in the
/// background and call `done` with its bytes, or why it failed.
pub fn fetch(path: &str, done: Box<dyn FnOnce(Result<Vec<u8>, String>)>) {
    let path = path.to_string();
    wasm_bindgen_futures::spawn_local(async move { done(bytes(&path).await) });
}

async fn bytes(path: &str) -> Result<Vec<u8>, String> {
    let window = web_sys::window().ok_or("no window")?;
    let response = JsFuture::from(window.fetch_with_str(path)).await.map_err(|e| describe(&e))?;
    let response: web_sys::Response = response.dyn_into().map_err(|_| "no response".to_string())?;
    if !response.ok() {
        return Err(format!("HTTP {}", response.status()));
    }
    let buffer = JsFuture::from(response.array_buffer().map_err(|e| describe(&e))?).await.map_err(|e| describe(&e))?;
    Ok(js_sys::Uint8Array::new(&buffer).to_vec())
}

fn describe(error: &wasm_bindgen::JsValue) -> String {
    error.as_string().or_else(|| error.dyn_ref::<js_sys::Error>().map(|e| String::from(e.message()))).unwrap_or_else(|| "network error".into())
}
