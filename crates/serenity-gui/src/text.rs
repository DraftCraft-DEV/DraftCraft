//! Text: measuring it, and either drawing it here or recording it for the window to draw.
//!
//! Two ways text reaches the screen, and the difference is not cosmetic:
//!
//! * **On the host** (and in every test) the raster blits a hand-written 5×7 face ([`crate::font`]). That keeps
//!   `--shot` and the tests rendering the whole window without an OS, which is what the port's evidence is made of.
//! * **On SerenityOS** the runs are *recorded* and the window's own `Gfx::Painter` draws them with the desktop font,
//!   so the chrome gets proportional, hinted, anti-aliased glyphs and the OS's Unicode fallback.
//!
//! Both have to agree about how wide a string is, or a layout computed by one does not fit the other. [`width`] is
//! therefore the one entry point: it asks the OS on the target and the bitmap face everywhere else.

/// One piece of text to draw: where, how big, how heavy, and what.
#[derive(Clone, Debug, PartialEq)]
pub struct TextRun {
    pub x: f64,
    pub y: f64,
    pub size: f64,
    pub rot: f64,
    /// horizontal, vertical alignment, as the raster's text takes them: (0 left, 1 centre, 2 right) ×
    /// (0 baseline, 1 top, 2 middle, 3 top)
    pub align: (u8, u8),
    pub text: String,
    pub rgb: u32,
    pub bold: bool,
    /// the clip rectangle the run must be drawn inside, if any: the canvas band, for text that belongs to the drawing
    pub clip: Option<(i64, i64, i64, i64)>,
}

impl TextRun {
    /// What the OS painter calls each alignment: 0 left baseline, 1 centre top, 2 right top, 3 centre middle,
    /// 4 right middle, 5 centre baseline, 6 right baseline, 7 left top, 8 left middle.
    pub fn alignment(&self) -> u8 {
        match (self.align.0, self.align.1) {
            (1, 1 | 3) => 1,
            (2, 1 | 3) => 2,
            (1, 2) => 3,
            (2, 2) => 4,
            (1, _) => 5,
            (2, _) => 6,
            (_, 1 | 3) => 7,
            (_, 2) => 8,
            _ => 0,
        }
    }
}

/// Where the recorded runs live. On the target: a plain static behind a lock, because the window is single-threaded
/// and the crate avoids thread-locals across the C ABI. On the host: thread-locals, so tests get isolation.
#[cfg(not(target_os = "serenity"))]
mod runs {
    use super::TextRun;
    use std::cell::RefCell;

    thread_local! {
        static RUNS: RefCell<Vec<TextRun>> = const { RefCell::new(Vec::new()) };
    }
    pub fn with<R>(f: impl FnOnce(&mut Vec<TextRun>) -> R) -> R {
        RUNS.with(|r| f(&mut r.borrow_mut()))
    }
}

#[cfg(target_os = "serenity")]
mod runs {
    use super::TextRun;
    static RUNS: std::sync::Mutex<Vec<TextRun>> = std::sync::Mutex::new(Vec::new());
    pub fn with<R>(f: impl FnOnce(&mut Vec<TextRun>) -> R) -> R {
        // a poisoned lock means a panic escaped a paint; the runs are still a plain Vec and the window can draw it
        let mut guard = RUNS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        f(&mut guard)
    }
}

fn runs_with<R>(f: impl FnOnce(&mut Vec<TextRun>) -> R) -> R {
    runs::with(f)
}

/// Record a run instead of drawing it (the target's path).
pub fn push(run: TextRun) {
    runs_with(|runs| runs.push(run));
}

/// Visit the runs recorded by the last paint, without taking them (the window draws them from inside its paint).
pub fn with_runs<R>(f: impl FnOnce(&[TextRun]) -> R) -> R {
    runs_with(|runs| f(runs))
}

/// How many runs the last paint recorded.
pub fn count() -> usize {
    runs_with(|runs| runs.len())
}

/// Take the runs recorded since the last call, so the window can draw them and they cannot grow without bound.
pub fn take() -> Vec<TextRun> {
    runs_with(core::mem::take)
}

/// Whether text is recorded for the window instead of drawn by the raster.
#[cfg(not(target_os = "serenity"))]
pub fn records_runs() -> bool {
    RECORD.with(|c| c.get())
}

#[cfg(target_os = "serenity")]
pub fn records_runs() -> bool {
    true
}

/// Record (true) or draw (false) text from here on; a no-op off the target, where nothing draws the runs.
pub fn set_recording(on: bool) {
    #[cfg(not(target_os = "serenity"))]
    RECORD.with(|c| c.set(on));
    #[cfg(target_os = "serenity")]
    let _ = on;
}

#[cfg(not(target_os = "serenity"))]
thread_local! {
    static RECORD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// How wide `text` is at `size` pixels: the OS's own metric on SerenityOS, the bitmap face's everywhere else.
pub fn width(text: &str, size: f64, bold: bool) -> f64 {
    // the OS face answers only once a GUI exists: headless (`--shot`) measures with the bitmap face, and asking the
    // font database before that aborts the process (measured in the CadCraft port, SER106/SER110)
    #[cfg(target_os = "serenity")]
    if crate::ffi::gui_ready() {
        let w = crate::ffi::text_width(text, size, bold);
        if w > 0.0 {
            return w;
        }
    }
    let _ = bold;
    crate::font::text_width(text, size)
}
