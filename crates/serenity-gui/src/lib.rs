//! DraftCraft on SerenityOS: the Rust half of the window.
//!
//! The CadCraft port established the shape this crate follows (`~/cadcraft-port/cadcraft-rust/crates/serenity-gui`):
//! SerenityOS has no X11/Wayland and no Vulkan, so the drawing is rasterised on the CPU into a `0xAARRGGBB`
//! buffer, and one small C++ shim (`ports/serenity/gui-shim/dcgui.cpp`) owns the only `LibGUI` window, handing Rust
//! a pixel buffer per paint and forwarding pointer and key events as plain integers.
//!
//! What lives where:
//! * [`frame`] — the pixel buffer and its primitives (the chrome and the drawing both paint into it).
//! * [`text`] — measuring text and either rastering the bitmap face or recording the run for the OS font.
//! * [`chrome`] — the Windows-style top (application bar, ribbon tabs and panels) and the status strip, laid out
//!   from `draftcraft-ribbon`'s data so this frontend and the egui one share one arrangement.
//! * [`icons`] — the ribbon's icons, drawn in code on a 16×16 grid (no image files, as in the egui frontend).
//! * [`ffi`] — the only `unsafe` in the crate: the C ABI to the shim.
//!
//! On any host other than SerenityOS everything here still compiles and runs; there is simply no window to open, and
//! `--shot` writes the frame the window would have shown.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![deny(unsafe_code)]

pub mod chrome;
pub mod ffi;
pub mod font;
pub mod frame;
pub mod icons;
pub mod text;

pub use chrome::{Action, Chrome, Dock, LayerRow, LayerZone, Layout, Metrics, PropertyRow};
pub use frame::Frame;

/// What the window asks an application for. The default window (a drawing viewer) implements this in
/// `apps/draftcraft-serenity`.
pub trait App {
    fn paint(&mut self, pixels: &mut [u32], width: usize, height: usize);
    /// `kind`: 0 move, 1 down, 2 up, 3 leave. `buttons` bit0 primary, bit1 secondary, bit2 middle.
    fn pointer(&mut self, kind: i32, x: f64, y: f64, buttons: i32);
    /// wheel in notches, positive = down/away.
    fn wheel(&mut self, dx: i32, dy: i32, x: f64, y: f64);
    /// An ASCII key (see the shim's translation) and the modifier bitmask: 1 shift, 2 ctrl, 4 alt, 8 super.
    fn key(&mut self, key: i32, mods: i32);
    fn resize(&mut self, width: usize, height: usize);
}

/// The window's colours. The chrome follows the Windows-style palette the egui frontend uses; the canvas keeps its
/// own dark theme so the drawing reads the same as on the desktop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    /// the application bar and the ribbon's tab row
    pub bar: u32,
    /// the ribbon body
    pub ribbon: u32,
    /// a panel's raised face
    pub face: u32,
    /// the light edge of a raised face
    pub light: u32,
    /// the shadow under a raised face
    pub shadow: u32,
    /// text on the chrome
    pub ink: u32,
    /// dimmed text and separators
    pub dim: u32,
    /// the active tab and a pressed button
    pub accent: u32,
    /// the drawing background
    pub canvas: u32,
    /// the status strip
    pub status: u32,
    /// the command line's field
    pub field: u32,
    /// the drawing's paper sheet
    pub paper: u32,
}

impl Default for Theme {
    fn default() -> Self {
        Theme {
            bar: 0xFF2B2B2B,
            ribbon: 0xFF333333,
            face: 0xFF3C3C3C,
            light: 0xFF4A4A4A,
            shadow: 0xFF242424,
            ink: 0xFFE8E8E8,
            dim: 0xFF9A9A9A,
            accent: 0xFF4EA1FF,
            canvas: 0xFF1E1E1E,
            status: 0xFF262626,
            field: 0xFF1A1A1A,
            paper: 0xFFF2F0EA,
        }
    }
}
