//! Design tokens. Colours were measured from the reference look (dark slate chrome, near-black
//! navy model space) and are DraftCraft's own values; every widget reads them from here.
//!
//! Two palettes: [`Tokens::DARK`] (the original look) and [`Tokens::LIGHT`]. The interface theme
//! changes the chrome (title and tool bar, menus, palettes, tabs, command line, status bar,
//! dialogs); the drawing area keeps its model-space colours in both, as drawing colours are not
//! part of the interface theme. [`Tokens::get`] returns the palette of the theme in use, which
//! [`CadApp::logic`](crate::CadApp::logic) resolves once per frame from the user's [`ThemePref`].

use std::cell::Cell;

use egui::{Color32, FontFamily, FontId, Theme, Visuals};
use serde::{Deserialize, Serialize};

/// The interface theme the user chose.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemePref {
    /// Follow the operating system's light/dark appearance, live.
    System,
    Light,
    /// The default: DraftCraft's original look.
    #[default]
    Dark,
    /// Pitch-black chrome and drawing area with a white grid: the Classic workspace's default look
    /// (`workspaces::Mode`). egui shows it as a dark theme with [`Tokens::BLACK`].
    Black,
}

/// The theme `System` uses when the OS (or browser) reports no appearance.
pub const SYSTEM_FALLBACK: Theme = Theme::Dark;

impl ThemePref {
    pub const ALL: [ThemePref; 4] = [ThemePref::System, ThemePref::Light, ThemePref::Dark, ThemePref::Black];

    pub fn as_str(self) -> &'static str {
        match self {
            ThemePref::System => "system",
            ThemePref::Light => "light",
            ThemePref::Dark => "dark",
            ThemePref::Black => "black",
        }
    }

    pub fn parse(s: &str) -> Option<ThemePref> {
        ThemePref::ALL.into_iter().find(|t| t.as_str().eq_ignore_ascii_case(s.trim()))
    }

    /// The theme to show, given what the OS reports (`ctx.system_theme()`).
    pub fn resolve(self, system: Option<Theme>) -> Theme {
        match self {
            ThemePref::System => system.unwrap_or(SYSTEM_FALLBACK),
            ThemePref::Light => Theme::Light,
            ThemePref::Dark | ThemePref::Black => Theme::Dark,
        }
    }

    /// Whether this choice shows the black palette ([`Tokens::BLACK`]).
    pub fn is_black(self) -> bool {
        self == ThemePref::Black
    }
}

thread_local! {
    /// The theme in use on the UI thread (set by [`set_active`] each frame).
    static ACTIVE: Cell<Theme> = const { Cell::new(Theme::Dark) };
    /// The black palette is in use on the UI thread (set by [`set_black`] each frame).
    static BLACK: Cell<bool> = const { Cell::new(false) };
}

/// The theme [`Tokens::get`] returns colours for.
pub fn active() -> Theme {
    ACTIVE.with(Cell::get)
}

pub fn set_active(theme: Theme) {
    ACTIVE.with(|a| a.set(theme));
}

/// Whether [`Tokens::get`] returns the black palette ([`ThemePref::Black`]) for the dark theme.
pub fn black() -> bool {
    BLACK.with(Cell::get)
}

/// Show the black palette in place of the dark one (or not), on this thread.
pub fn set_black(on: bool) {
    BLACK.with(|b| b.set(on));
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tokens {
    pub chrome: Color32,
    pub chrome_dark: Color32,
    pub panel: Color32,
    pub tab_active: Color32,
    pub control: Color32,
    pub control_hover: Color32,
    pub border: Color32,
    pub canvas: Color32,
    pub grid_minor: Color32,
    pub grid_major: Color32,
    pub axis_x: Color32,
    pub axis_y: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub text_faint: Color32,
    pub icon: Color32,
    pub icon_accent: Color32,
    pub icon_point: Color32,
    pub accent: Color32,
    pub selection: Color32,
    pub hover: Color32,
    pub grip: Color32,
    pub grip_hot: Color32,
    /// Grips of dynamic block references (AutoCAD's GRIPDYNCOLOR).
    pub grip_dyn: Color32,
    pub snap: Color32,
    /// COMPARE: objects only in this drawing, only in the other one, and the areas of change.
    pub compare_this: Color32,
    pub compare_other: Color32,
    pub compare_area: Color32,
    pub window_stroke: Color32,
    pub crossing_stroke: Color32,
    pub cmd_bg: Color32,
    pub toggle_on: Color32,
    /// Text fields and other inset (extreme) backgrounds.
    pub field: Color32,
    /// Selected text and selected list rows.
    pub select_bg: Color32,
    /// Lines and labels drawn straight onto the drawing area (UCS icon, viewport label, rubber
    /// bands): they follow the model-space background, not the interface theme.
    pub canvas_ink: Color32,
    /// The command-line history lines behind the input bar.
    pub cmd_history: Color32,
    pub cmd_border: Color32,
    /// Command-line keywords (`[Undo/Close]`) and their hover background.
    pub cmd_keyword: Color32,
    pub cmd_keyword_hover: Color32,
    /// The command-line AutoComplete list: background and the highlighted first row.
    pub list_bg: Color32,
    pub list_row: Color32,
    /// Transient warnings (status bar messages).
    pub warn: Color32,
    /// The drawing-area crosshair cursor and its pick box.
    pub crosshair: Color32,
    /// The sheet of paper on a layout tab.
    pub paper: Color32,
}

impl Tokens {
    pub const DARK: Tokens = Tokens {
        chrome: Color32::from_rgb(0x3b, 0x44, 0x53),
        chrome_dark: Color32::from_rgb(0x31, 0x38, 0x44),
        panel: Color32::from_rgb(0x3c, 0x44, 0x52),
        tab_active: Color32::from_rgb(0x4e, 0x5a, 0x6e),
        control: Color32::from_rgb(0x50, 0x5a, 0x6d),
        control_hover: Color32::from_rgb(0x5c, 0x67, 0x7c),
        border: Color32::from_rgb(0x23, 0x29, 0x30),
        canvas: Color32::from_rgb(0x22, 0x28, 0x2f),
        grid_minor: Color32::from_rgb(0x29, 0x30, 0x3a),
        grid_major: Color32::from_rgb(0x31, 0x39, 0x45),
        axis_x: Color32::from_rgb(0x56, 0x28, 0x29),
        axis_y: Color32::from_rgb(0x28, 0x4a, 0x2e),
        text: Color32::from_rgb(0xd7, 0xdb, 0xe0),
        text_dim: Color32::from_rgb(0xa3, 0xaa, 0xb4),
        text_faint: Color32::from_rgb(0x87, 0x8d, 0x96),
        icon: Color32::from_rgb(0xcf, 0xd4, 0xdb),
        icon_accent: Color32::from_rgb(0x4f, 0xa3, 0xf7),
        icon_point: Color32::from_rgb(0xf0, 0x7a, 0x3a),
        accent: Color32::from_rgb(0x3d, 0x8b, 0xfd),
        selection: Color32::from_rgb(0x4a, 0x8f, 0xff),
        hover: Color32::from_rgb(0x9c, 0xc6, 0xff),
        grip: Color32::from_rgb(0x2f, 0x6b, 0xff),
        grip_hot: Color32::from_rgb(0xff, 0x3b, 0x3b),
        grip_dyn: Color32::from_rgb(0x26, 0xc6, 0xe8),
        snap: Color32::from_rgb(0x2f, 0xd0, 0x62),
        compare_this: Color32::from_rgb(0x4c, 0xd9, 0x7b),
        compare_other: Color32::from_rgb(0xff, 0x5c, 0x5c),
        compare_area: Color32::from_rgb(0xff, 0xb4, 0x3c),
        window_stroke: Color32::from_rgb(0x6f, 0xa8, 0xff),
        crossing_stroke: Color32::from_rgb(0x7f, 0xe0, 0x7f),
        cmd_bg: Color32::from_rgba_premultiplied(0x34, 0x3c, 0x4a, 0xf0),
        toggle_on: Color32::from_rgb(0x3d, 0x8b, 0xfd),
        field: Color32::from_rgb(0x31, 0x38, 0x44),
        select_bg: Color32::from_rgb(0x3d, 0x8b, 0xfd),
        canvas_ink: Color32::from_rgb(0xa3, 0xaa, 0xb4),
        cmd_history: Color32::from_rgba_unmultiplied_const(0x2a, 0x30, 0x3a, 170),
        cmd_border: Color32::from_rgb(0x55, 0x5f, 0x70),
        cmd_keyword: Color32::from_rgb(0x8f, 0xc1, 0xff),
        cmd_keyword_hover: Color32::from_rgb(0x2f, 0x5e, 0xa8),
        list_bg: Color32::from_rgb(0x2b, 0x31, 0x3b),
        list_row: Color32::from_rgb(0x3a, 0x42, 0x50),
        warn: Color32::from_rgb(0xff, 0xd0, 0x80),
        crosshair: Color32::from_rgb(0xe8, 0xe8, 0xe8),
        paper: Color32::WHITE,
    };

    /// Light grey chrome with dark text. The drawing-area colours (canvas, grid, axes, selection,
    /// grips, snap markers, selection windows) are the same as [`Tokens::DARK`]'s.
    pub const LIGHT: Tokens = Tokens {
        chrome: Color32::from_rgb(0xe4, 0xe7, 0xeb),
        chrome_dark: Color32::from_rgb(0xd5, 0xd9, 0xdf),
        panel: Color32::from_rgb(0xee, 0xf0, 0xf3),
        tab_active: Color32::from_rgb(0xc8, 0xd3, 0xe2),
        control: Color32::from_rgb(0xdc, 0xe0, 0xe6),
        control_hover: Color32::from_rgb(0xcb, 0xd2, 0xdc),
        border: Color32::from_rgb(0xb3, 0xba, 0xc4),
        text: Color32::from_rgb(0x1d, 0x23, 0x2b),
        text_dim: Color32::from_rgb(0x47, 0x50, 0x5c),
        text_faint: Color32::from_rgb(0x62, 0x6a, 0x76),
        icon: Color32::from_rgb(0x34, 0x3c, 0x48),
        icon_accent: Color32::from_rgb(0x1b, 0x6f, 0xd6),
        icon_point: Color32::from_rgb(0xd3, 0x5a, 0x1c),
        accent: Color32::from_rgb(0x2f, 0x7c, 0xf6),
        cmd_bg: Color32::from_rgba_unmultiplied_const(0xf9, 0xfa, 0xfb, 0xf0),
        toggle_on: Color32::from_rgb(0x2f, 0x7c, 0xf6),
        field: Color32::from_rgb(0xff, 0xff, 0xff),
        select_bg: Color32::from_rgb(0xb6, 0xd3, 0xfb),
        cmd_history: Color32::from_rgba_unmultiplied_const(0xf0, 0xf2, 0xf5, 0xdc),
        cmd_border: Color32::from_rgb(0xa9, 0xb0, 0xba),
        cmd_keyword: Color32::from_rgb(0x15, 0x59, 0xc0),
        cmd_keyword_hover: Color32::from_rgb(0xcf, 0xe0, 0xfa),
        list_bg: Color32::from_rgb(0xfb, 0xfc, 0xfd),
        list_row: Color32::from_rgb(0xe3, 0xe8, 0xef),
        warn: Color32::from_rgb(0x8a, 0x53, 0x00),
        ..Tokens::DARK
    };

    /// Pitch-black chrome, ribbon and panels, a pure black drawing area with a white grid, crisp
    /// white text and a cool blue accent: the Classic workspace's default look ([`ThemePref::Black`]).
    pub const BLACK: Tokens = Tokens {
        chrome: Color32::from_rgb(0x00, 0x00, 0x00),
        chrome_dark: Color32::from_rgb(0x00, 0x00, 0x00),
        panel: Color32::from_rgb(0x05, 0x05, 0x06),
        tab_active: Color32::from_rgb(0x1c, 0x1e, 0x22),
        control: Color32::from_rgb(0x14, 0x15, 0x17),
        control_hover: Color32::from_rgb(0x2a, 0x2d, 0x33),
        border: Color32::from_rgb(0x33, 0x35, 0x3a),
        canvas: Color32::from_rgb(0x00, 0x00, 0x00),
        // White over black, kept low (white at about 22 % and 45 %) so the drawing reads over it.
        grid_minor: Color32::from_rgb(0x38, 0x38, 0x38),
        grid_major: Color32::from_rgb(0x73, 0x73, 0x73),
        axis_x: Color32::from_rgb(0x8a, 0x2c, 0x2c),
        axis_y: Color32::from_rgb(0x2c, 0x80, 0x3a),
        text: Color32::from_rgb(0xff, 0xff, 0xff),
        text_dim: Color32::from_rgb(0xd2, 0xd4, 0xd8),
        text_faint: Color32::from_rgb(0xa0, 0xa3, 0xa8),
        icon: Color32::from_rgb(0xf2, 0xf3, 0xf5),
        icon_accent: Color32::from_rgb(0x4c, 0xa8, 0xff),
        accent: Color32::from_rgb(0x2e, 0x9b, 0xff),
        cmd_bg: Color32::from_rgba_premultiplied(0x00, 0x00, 0x00, 0xf0),
        toggle_on: Color32::from_rgb(0x2e, 0x9b, 0xff),
        field: Color32::from_rgb(0x0c, 0x0c, 0x0e),
        select_bg: Color32::from_rgb(0x1f, 0x6f, 0xd0),
        canvas_ink: Color32::from_rgb(0xd2, 0xd4, 0xd8),
        cmd_history: Color32::from_rgba_unmultiplied_const(0x00, 0x00, 0x00, 190),
        cmd_border: Color32::from_rgb(0x3a, 0x3d, 0x44),
        cmd_keyword: Color32::from_rgb(0x7c, 0xc0, 0xff),
        cmd_keyword_hover: Color32::from_rgb(0x1f, 0x4f, 0x8f),
        list_bg: Color32::from_rgb(0x08, 0x08, 0x0a),
        list_row: Color32::from_rgb(0x1c, 0x1e, 0x22),
        crosshair: Color32::from_rgb(0xff, 0xff, 0xff),
        ..Tokens::DARK
    };

    /// The palette of `theme`.
    pub fn of(theme: Theme) -> Tokens {
        match theme {
            Theme::Dark => Tokens::DARK,
            Theme::Light => Tokens::LIGHT,
        }
    }

    /// The palette of the theme in use, with the user's drawing-area colours ([`set_canvas`]).
    pub fn get() -> Tokens {
        let theme = active();
        let base = if black() && theme == Theme::Dark { Tokens::BLACK } else { Tokens::of(theme) };
        let t = CANVAS.with(Cell::get).over(base);
        MODE_COLORS.with(Cell::get).over(t)
    }

    /// The colour `key` (one of [`COLOR_KEYS`]) of these tokens.
    pub fn color_of(&self, key: &str) -> Option<Color32> {
        Some(match key {
            "titleBar" => self.chrome_dark,
            "ribbon" => self.chrome,
            "panel" => self.panel,
            "tabActive" => self.tab_active,
            "tabInactive" => self.control,
            "text" => self.text,
            "accent" => self.accent,
            "modelBackground" => self.canvas,
            "paperBackground" => self.paper,
            "gridMinor" => self.grid_minor,
            "gridMajor" => self.grid_major,
            "crosshair" => self.crosshair,
            "selection" => self.selection,
            _ => return None,
        })
    }
}

/// The interface colours a workspace mode lets the user change (Options ▸ Display ▸ Colors and
/// `options {"colors": {mode: {key: "#rrggbb[aa]"}}}`).
pub const COLOR_KEYS: [&str; 13] = [
    "titleBar",
    "ribbon",
    "panel",
    "tabActive",
    "tabInactive",
    "text",
    "accent",
    "modelBackground",
    "paperBackground",
    "gridMinor",
    "gridMajor",
    "crosshair",
    "selection",
];

/// Colour presets a mode's colours can be set from (Options ▸ Colors, `options {colors: {mode:
/// "ARES"}}`): every colour each one names, by [`COLOR_KEYS`] key. "Default" names none (every
/// colour back to the mode's own). "DraftSight" is a black drawing area with mid-grey toolbars
/// and light text; "ARES" charcoal chrome with an orange accent and a grey grid on black. They are
/// our own approximations of those looks: colours only, nothing else of those programs.
pub const COLOR_PRESETS: &[(&str, &[(&str, &str)])] = &[
    ("Default", &[]),
    (
        "DraftSight",
        &[
            ("titleBar", "#3a3a3a"),
            ("ribbon", "#4b4b4b"),
            ("panel", "#454545"),
            ("tabActive", "#5e5e5e"),
            ("tabInactive", "#3d3d3d"),
            ("text", "#f0f0f0"),
            ("accent", "#4a90d9"),
            ("modelBackground", "#000000"),
            ("gridMinor", "#3c3c3c"),
            ("gridMajor", "#6a6a6a"),
            ("crosshair", "#ffffff"),
        ],
    ),
    (
        "ARES",
        &[
            ("titleBar", "#1a1a1a"),
            ("ribbon", "#1e1e1e"),
            ("panel", "#252526"),
            ("tabActive", "#3a3a3a"),
            ("tabInactive", "#2a2a2a"),
            ("text", "#e8e8e8"),
            ("accent", "#f28a1e"),
            ("modelBackground", "#000000"),
            ("gridMinor", "#2c2c2c"),
            ("gridMajor", "#505050"),
            ("crosshair", "#ffffff"),
        ],
    ),
];

/// The preset named `name` (any case): its colours.
pub fn color_preset(name: &str) -> Option<&'static [(&'static str, &'static str)]> {
    COLOR_PRESETS.iter().find(|(n, _)| n.eq_ignore_ascii_case(name.trim())).map(|(_, c)| *c)
}

/// The presets' names, in order.
pub fn preset_names() -> Vec<&'static str> {
    COLOR_PRESETS.iter().map(|(n, _)| *n).collect()
}

/// The current workspace mode's colour overrides, in [`COLOR_KEYS`] order; `None` keeps the
/// mode's default (the theme's colour).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ModeColors(pub [Option<Color32>; 13]);

impl ModeColors {
    fn get(&self, key: &str) -> Option<Color32> {
        let i = COLOR_KEYS.iter().position(|k| *k == key)?;
        self.0.get(i).copied().flatten()
    }

    fn over(self, t: Tokens) -> Tokens {
        let mut t = match self.get("modelBackground") {
            Some(bg) => t.with_model_background(bg),
            None => t,
        };
        let set = |slot: &mut Color32, key: &str| {
            if let Some(c) = self.get(key) {
                *slot = c;
            }
        };
        set(&mut t.chrome_dark, "titleBar");
        set(&mut t.chrome, "ribbon");
        set(&mut t.panel, "panel");
        set(&mut t.tab_active, "tabActive");
        set(&mut t.control, "tabInactive");
        set(&mut t.text, "text");
        set(&mut t.accent, "accent");
        set(&mut t.toggle_on, "accent");
        set(&mut t.paper, "paperBackground");
        set(&mut t.grid_minor, "gridMinor");
        set(&mut t.grid_major, "gridMajor");
        set(&mut t.crosshair, "crosshair");
        set(&mut t.selection, "selection");
        t
    }
}

thread_local! {
    /// The current mode's colour overrides on the UI thread (set by [`set_mode_colors`] each frame).
    static MODE_COLORS: Cell<ModeColors> = Cell::new(ModeColors::default());
}

/// Use `c` as the current workspace mode's colours on this thread.
pub fn set_mode_colors(c: ModeColors) {
    MODE_COLORS.with(|v| v.set(c));
}

impl Tokens {
    /// The tokens a mode shows with no colour of its own: the theme's (black for `black`), with
    /// the user's drawing-area options ([`set_canvas`]).
    pub fn mode_default(theme: Theme, black: bool) -> Tokens {
        let base = if black && theme == Theme::Dark { Tokens::BLACK } else { Tokens::of(theme) };
        CANVAS.with(Cell::get).over(base)
    }

    /// These tokens with `bg` as the model-space background: the grid, axes, crosshair and the
    /// lines drawn on the drawing area are recomputed to stay visible on it.
    pub fn with_model_background(self, bg: Color32) -> Tokens {
        let light = luminance(bg) > 0.5;
        let ink = if light { Color32::BLACK } else { Color32::WHITE };
        Tokens {
            canvas: bg,
            grid_minor: mix(bg, ink, 0.05),
            grid_major: mix(bg, ink, 0.11),
            axis_x: mix(bg, Color32::from_rgb(0xd0, 0x30, 0x30), 0.3),
            axis_y: mix(bg, Color32::from_rgb(0x30, 0xb0, 0x40), 0.3),
            canvas_ink: if light { Color32::from_rgb(0x47, 0x50, 0x5c) } else { Tokens::DARK.canvas_ink },
            crosshair: crosshair_color(bg),
            ..self
        }
    }
}

/// The thin crosshair and pickbox contrast with the surface under their centre.
pub(crate) fn crosshair_color(background: Color32) -> Color32 {
    if luminance(background) > 0.5 { Color32::from_rgb(0x20, 0x20, 0x20) } else { Tokens::DARK.crosshair }
}

/// The user's drawing-area preferences (Options ▸ Display and Drafting); `None` keeps the theme's
/// colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Canvas {
    pub model: Option<Color32>,
    pub paper: Option<Color32>,
    /// The side of an object snap marker, in points.
    pub snap_marker: f32,
    /// The colour selected objects are highlighted in.
    pub selection: Option<Color32>,
}

/// The default object snap marker size.
pub const SNAP_MARKER: f32 = 11.0;

impl Default for Canvas {
    fn default() -> Self {
        Canvas { model: None, paper: None, snap_marker: SNAP_MARKER, selection: None }
    }
}

impl Canvas {
    fn over(self, t: Tokens) -> Tokens {
        let t = match self.model {
            Some(bg) => t.with_model_background(bg),
            None => t,
        };
        Tokens { paper: self.paper.unwrap_or(t.paper), selection: self.selection.unwrap_or(t.selection), ..t }
    }
}

thread_local! {
    /// The drawing-area preferences in use on the UI thread (set by [`set_canvas`] each frame).
    static CANVAS: Cell<Canvas> = Cell::new(Canvas::default());
}

pub fn set_canvas(c: Canvas) {
    CANVAS.with(|v| v.set(c));
}

/// Half the side of an object snap marker, in points.
pub fn snap_marker_half() -> f32 {
    CANVAS.with(Cell::get).snap_marker / 2.0
}

/// Relative luminance of `c` (0 black … 1 white).
pub fn luminance(c: Color32) -> f32 {
    (0.299 * f32::from(c.r()) + 0.587 * f32::from(c.g()) + 0.114 * f32::from(c.b())) / 255.0
}

/// `a` moved the fraction `f` towards `b`.
fn mix(a: Color32, b: Color32, f: f32) -> Color32 {
    let m = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * f).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

pub fn small() -> FontId {
    FontId::new(11.5, FontFamily::Proportional)
}
pub fn body() -> FontId {
    FontId::new(12.5, FontFamily::Proportional)
}
pub fn mono() -> FontId {
    FontId::new(12.0, FontFamily::Monospace)
}

/// Load a system UI font at run time when one is installed (not bundled), else keep egui's
/// bundled bounded Latin/icon faces (`default_fonts` + `monochrome_emoji_fonts`, enabled in the
/// workspace manifest for native and web); then CJK fonts after the Latin ones, so Latin text
/// keeps its look, in every interface
/// language: file, layout and layer names can be Japanese or Chinese whatever the interface
/// shows (#513). In a Chinese interface (`language` "zh…") the Chinese font comes first, else a
/// Japanese one, so names take their own glyph forms; in an Arabic interface an installed
/// Arabic font follows, and in a Tamil one an installed Tamil font ([`tamil_font`]). The
/// embedded Georgian face loads in every language, so the language picker can show ქართული. A
/// font embedded from craft-fonts comes
/// last, for systems without any (and the web build, which has no system fonts). A Korean
/// interface adds a Hangul font only when the CJK font found doesn't cover Hangul
/// ([`korean_font`]).
pub fn install_fonts(ctx: &egui::Context, language: &str) {
    crate::mtext_editor::install_diameter_glyph(ctx);
    let mut fonts = egui::FontDefinitions::default();
    let mut added: Vec<(String, std::sync::Arc<egui::FontData>)> = Vec::new();
    #[cfg(not(target_arch = "wasm32"))]
    let chinese = language.starts_with("zh");
    #[cfg(not(target_arch = "wasm32"))]
    {
        for path in system_ui_candidates() {
            // A Vietnamese interface takes the first one with its letters.
            if language == "vi" && vietnamese_font() != Some(std::path::Path::new(path)) {
                continue;
            }
            // Azərbaycan dili and Avañe'ẽ likewise take the first one with their letters.
            if !extra_latin_letters(language).is_empty() && latin_font(language) != Some(std::path::Path::new(path)) {
                continue;
            }
            if let Ok(bytes) = std::fs::read(path) {
                fonts.font_data.insert("system-ui".into(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
                if let Some(f) = fonts.families.get_mut(&FontFamily::Proportional) {
                    f.insert(0, "system-ui".into());
                }
                // Keep Hack first in Monospace, then use the system face for glyphs Hack lacks.
                if let Some(f) = fonts.families.get_mut(&FontFamily::Monospace) {
                    let at = f.iter().position(|name| name == "Hack").map_or(0, |i| i + 1);
                    f.insert(at, "system-ui".into());
                }
                break;
            }
        }
        let mut paths: Vec<&std::path::Path> = Vec::new();
        if !chinese {
            paths.extend(japanese_font());
        }
        // 繁體中文: a Traditional Chinese face first, for its glyph forms, where there is one.
        if language == "zh-TW" {
            paths.extend(traditional_chinese_font());
        }
        paths.extend(cjk_font());
        paths.dedup();
        added.extend(
            paths
                .into_iter()
                .filter_map(|p| read_capped(p, MAX_UI_FONT_BYTES))
                .enumerate()
                .map(|(i, bytes)| (format!("system-cjk-{i}"), std::sync::Arc::new(egui::FontData::from_owned(bytes)))),
        );
        // العربية: an installed Arabic face after the Latin ones (egui's bundled faces carry no
        // Arabic glyphs), for the Arabic interface.
        if language == "ar"
            && let Some(bytes) = arabic_font().and_then(|p| read_capped(p, MAX_UI_FONT_BYTES))
        {
            added.push(("system-arabic".into(), std::sync::Arc::new(egui::FontData::from_owned(bytes))));
        }
        // தமிழ்: likewise an installed Tamil face, for the Tamil interface.
        if language == "ta"
            && let Some(bytes) = tamil_font().and_then(|p| read_capped(p, MAX_UI_FONT_BYTES))
        {
            added.push(("system-tamil".into(), std::sync::Arc::new(egui::FontData::from_owned(bytes))));
        }
        // עברית, हिन्दी, বাংলা, తెలుగు, ไทย, ລາວ, فارسی, اردو: an installed face for the script, for
        // that interface only.
        if let Some(bytes) = script_font(language).and_then(|p| read_capped(p, MAX_UI_FONT_BYTES)) {
            added.push(("system-script".into(), std::sync::Arc::new(egui::FontData::from_owned(bytes))));
        }
    }
    let embedded = craft_fonts();
    added.extend(
        embedded_ui_faces(&embedded, language)
            .into_iter()
            .map(|f| (format!("craft-{}", f.stem()), std::sync::Arc::new(egui::FontData::from_static(f.bytes)))),
    );
    // Korean: Noto Sans CJK and most CJK fonts above already cover Hangul; else a Hangul font.
    if language == "ko"
        && !cjk_covers_hangul()
        && let Some(face) = korean_font()
    {
        let mut data = egui::FontData::from_owned(face.bytes.as_ref().clone());
        data.index = face.index;
        added.push(("korean-ui".into(), std::sync::Arc::new(data)));
    }
    for (name, data) in added {
        fonts.font_data.insert(name.clone(), data);
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            if let Some(f) = fonts.families.get_mut(&family) {
                f.push(name.clone());
            }
        }
    }
    // `default_fonts` supplies Ubuntu-Light (Proportional) and Hack (Monospace). Hack also
    // carries the modifier symbols (⇧) that proportional shortcut labels use; keep it as a
    // bounded late fallback when Ubuntu-Light lacks one. The monochrome emoji face (enabled by
    // `monochrome_emoji_fonts`) supplies ⌘ in both families.
    if fonts.font_data.contains_key("Hack")
        && let Some(f) = fonts.families.get_mut(&FontFamily::Proportional)
        && !f.iter().any(|name| name == "Hack")
    {
        f.push("Hack".into());
    }
    ctx.set_fonts(fonts);
}

/// The system interface fonts [`install_fonts`] looks for, in order; it loads the first installed
/// one ahead of egui's bundled faces.
#[cfg(not(target_arch = "wasm32"))]
fn system_ui_candidates() -> &'static [&'static str] {
    if cfg!(target_os = "macos") {
        &["/System/Library/Fonts/SFNS.ttf", "/System/Library/Fonts/Helvetica.ttc", "/Library/Fonts/Arial.ttf"]
    } else if cfg!(windows) {
        &["C:\\Windows\\Fonts\\segoeui.ttf", "C:\\Windows\\Fonts\\arial.ttf"]
    } else {
        &[
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/TTF/DejaVuSans.ttf",
            "/usr/share/fonts/noto/NotoSans-Regular.ttf",
            "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        ]
    }
}

/// The first of `candidates` that is `installed` and, for the Vietnamese interface, has the
/// Vietnamese letters: the system interface font [`install_fonts`] loads ahead of egui's faces.
#[cfg(not(target_arch = "wasm32"))]
fn ui_font_choice<'a>(
    candidates: &[&'a str],
    vietnamese: bool,
    installed: impl Fn(&str) -> bool,
    has_vietnamese: impl Fn(&str) -> bool,
) -> Option<&'a str> {
    candidates.iter().copied().find(|p| installed(p) && (!vietnamese || has_vietnamese(p)))
}

/// Whether `face` has every letter Vietnamese adds to Latin: the tone-marked vowels of Latin
/// Extended Additional (U+1EA0–U+1EF9), and ơ, ư, đ.
#[cfg(not(target_arch = "wasm32"))]
fn covers_vietnamese(face: &draftcraft_fonts::ttf::Face) -> bool {
    ('\u{1ea0}'..='\u{1ef9}').chain(['ơ', 'Ơ', 'ư', 'Ư', 'đ', 'Đ']).all(|c| face.has_glyph(c))
}

/// The system interface font the Vietnamese interface takes: the first of
/// [`system_ui_candidates`] whose first face (the one egui uses) has every Vietnamese letter.
/// Segoe UI, Arial, SF, DejaVu Sans and Noto Sans do; egui's bundled faces stop at Latin
/// Extended-A, so without one the interface stays English (as the web build does). Checked once.
pub fn vietnamese_font() -> Option<&'static std::path::Path> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        static FOUND: std::sync::OnceLock<Option<std::path::PathBuf>> = std::sync::OnceLock::new();
        FOUND
            .get_or_init(|| {
                let has_vietnamese = |p: &str| {
                    read_capped(std::path::Path::new(p), MAX_UI_FONT_BYTES)
                        .and_then(|bytes| draftcraft_fonts::ttf::faces(&std::sync::Arc::new(bytes)).into_iter().next())
                        .is_some_and(|face| covers_vietnamese(&face))
                };
                ui_font_choice(system_ui_candidates(), true, |p| std::path::Path::new(p).is_file(), has_vietnamese).map(std::path::PathBuf::from)
            })
            .as_deref()
    }
    #[cfg(target_arch = "wasm32")]
    None
}

/// The letters a Latin-script interface needs beyond egui's bundled faces: Azerbaijani ə, and
/// Guarani's nasal ẽ and ỹ with the combining tilde of g̃ (the bundled Hack face has those, but only
/// as a monospaced fallback that cannot place the tilde on a proportional g).
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn extra_latin_letters(language: &str) -> &'static [char] {
    match language {
        "az" => &['ə', 'Ə'],
        "gn" => &['ẽ', 'Ẽ', 'ỹ', 'Ỹ', '\u{303}'],
        _ => &[],
    }
}

/// The system interface font a Latin-script interface with [`extra_latin_letters`] takes: the
/// first of [`system_ui_candidates`] whose first face has them (Segoe UI, Arial, SF, DejaVu Sans
/// and Noto Sans do). Without one the interface stays English, as for Vietnamese. Checked once
/// per language.
pub fn latin_font(language: &str) -> Option<&'static std::path::Path> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        const LANGUAGES: [&str; 2] = ["az", "gn"];
        static FOUND: [std::sync::OnceLock<Option<std::path::PathBuf>>; LANGUAGES.len()] = [const { std::sync::OnceLock::new() }; LANGUAGES.len()];
        let found = FOUND.get(LANGUAGES.iter().position(|l| *l == language)?)?;
        let letters = extra_latin_letters(language);
        found
            .get_or_init(|| {
                let covers = |p: &str| {
                    read_capped(std::path::Path::new(p), MAX_UI_FONT_BYTES)
                        .and_then(|bytes| draftcraft_fonts::ttf::faces(&std::sync::Arc::new(bytes)).into_iter().next())
                        .is_some_and(|face| letters.iter().all(|c| face.has_glyph(*c)))
                };
                ui_font_choice(system_ui_candidates(), true, |p| std::path::Path::new(p).is_file(), covers).map(std::path::PathBuf::from)
            })
            .as_deref()
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = language;
        None
    }
}

/// Whether the interface in `current` shows the letters of `language` (Azərbaycan dili, Avañe'ẽ in
/// the language picker): that interface with its [`latin_font`], any other when the system
/// interface font it loads is that one.
pub fn shows_latin(language: &str, current: &str) -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let loaded = || ui_font_choice(system_ui_candidates(), false, |p| std::path::Path::new(p).is_file(), |_| true);
        latin_font(language).is_some_and(|a| current == language || loaded().is_some_and(|p| std::path::Path::new(p) == a))
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (language, current);
        false
    }
}

/// Whether the interface in `language` shows the Vietnamese letters (Tiếng Việt in the language
/// picker): the Vietnamese interface with [`vietnamese_font`], any other when the system interface
/// font it loads is that one.
pub fn shows_vietnamese(language: &str) -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let loaded = || ui_font_choice(system_ui_candidates(), false, |p| std::path::Path::new(p).is_file(), |_| true);
        vietnamese_font().is_some_and(|v| language == "vi" || loaded().is_some_and(|p| std::path::Path::new(p) == v))
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = language;
        false
    }
}

/// The faces `build.rs` embedded from craft-fonts that the interface loads, in order: every CJK
/// face, because file, layout and layer names can be Japanese or Chinese whatever the interface
/// shows (#513), with the interface's own face leading. A sans-serif face reads best, and a
/// Chinese interface takes the face with its own glyphs ahead of a Japanese one — a Japanese face
/// shares most ideographs but lacks the simplified-only ones (图 园 测), which would be tofu.
/// The Georgian face follows in every language (egui's bundled faces carry no Georgian glyphs, and
/// the picker names the language ქართული); العربية adds its Arabic face after those, and தமிழ்
/// its Tamil face.
fn embedded_ui_faces<'a>(faces: &[&'a draftcraft_fonts::CraftFont], language: &str) -> Vec<&'a draftcraft_fonts::CraftFont> {
    let cjk = |f: &&draftcraft_fonts::CraftFont| f.style == "Regular" && f.scripts.iter().any(|s| matches!(*s, "Jpan" | "Hans" | "Hant"));
    let mut out: Vec<_> = faces.iter().copied().filter(cjk).collect();
    out.sort_by_key(|f| !f.family.contains("Gothic") && !f.family.contains("Sans"));
    if language == "zh-TW" {
        // A Simplified face before a Japanese one: it has more Traditional characters.
        out.sort_by_key(|f| (!f.scripts.contains(&"Hant"), !f.scripts.contains(&"Hans")));
    } else if language.starts_with("zh") {
        out.sort_by_key(|f| !f.scripts.contains(&"Hans"));
    } else if language == "ja" {
        // 日本語: a Japanese face first, for its kana and Japanese glyph forms.
        out.sort_by_key(|f| !f.scripts.contains(&"Jpan"));
    }
    out.extend(faces.iter().copied().filter(|f| f.style == "Regular" && f.scripts.contains(&"Geor")));
    if language == "ar" {
        out.extend(faces.iter().copied().filter(|f| f.style == "Regular" && f.scripts.contains(&"Arab")));
    }
    if language == "ta" {
        out.extend(faces.iter().copied().filter(|f| f.style == "Regular" && f.scripts.contains(&"Taml")));
    }
    // עברית, हिन्दी, বাংলা, తెలుగు, ไทย, ລາວ, فارسی and اردو: the face for their script.
    if let Some(script) = ui_script(language) {
        out.extend(faces.iter().copied().filter(|f| f.style == "Regular" && f.scripts.contains(&script.script)));
    }
    out
}

/// Largest interface font file read or embedded face copied (CJK collections are 15–60 MB).
const MAX_UI_FONT_BYTES: u64 = 96 * 1024 * 1024;

#[cfg(not(target_arch = "wasm32"))]
fn read_capped(path: &std::path::Path, max: u64) -> Option<Vec<u8>> {
    use std::io::Read as _;
    let file = std::fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    if len == 0 || len > max {
        return None;
    }
    // Enforce the cap during the read too, even if the file grows after metadata was read.
    let mut bytes = Vec::new();
    file.take(max.saturating_add(1)).read_to_end(&mut bytes).ok()?;
    (!bytes.is_empty() && bytes.len() as u64 <= max).then_some(bytes)
}

/// An installed font with Chinese characters, for the Chinese interface; fonts are never bundled
/// (only looked for where the OS or common packages put them). Checked once.
pub fn cjk_font() -> Option<&'static std::path::Path> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        static FOUND: std::sync::OnceLock<Option<std::path::PathBuf>> = std::sync::OnceLock::new();
        FOUND
            .get_or_init(|| {
                let candidates: &[&str] = if cfg!(target_os = "macos") {
                    &["/System/Library/Fonts/PingFang.ttc", "/System/Library/Fonts/STHeiti Light.ttc", "/System/Library/Fonts/Hiragino Sans GB.ttc"]
                } else if cfg!(windows) {
                    &["C:\\Windows\\Fonts\\msyh.ttc", "C:\\Windows\\Fonts\\msyh.ttf", "C:\\Windows\\Fonts\\simsun.ttc"]
                } else {
                    &[
                        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
                        "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
                        "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc",
                        "/usr/share/fonts/opentype/noto/NotoSansCJKsc-Regular.otf",
                        "/usr/local/share/fonts/noto/NotoSansCJK-Regular.ttc",
                        "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
                        "/usr/share/fonts/wqy-microhei/wqy-microhei.ttc",
                        "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
                        "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
                    ]
                };
                candidates.iter().map(std::path::PathBuf::from).find(|p| p.is_file())
            })
            .as_deref()
    }
    #[cfg(target_arch = "wasm32")]
    None
}

/// An installed Traditional Chinese font, put ahead of [`cjk_font`] in the 繁體中文 interface so
/// its characters take the forms used in Taiwan; fonts are never bundled. Checked once.
pub fn traditional_chinese_font() -> Option<&'static std::path::Path> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        static FOUND: std::sync::OnceLock<Option<std::path::PathBuf>> = std::sync::OnceLock::new();
        FOUND
            .get_or_init(|| {
                let candidates: &[&str] = if cfg!(target_os = "macos") {
                    &[]
                } else if cfg!(windows) {
                    &["C:\\Windows\\Fonts\\msjh.ttc", "C:\\Windows\\Fonts\\msjh.ttf", "C:\\Windows\\Fonts\\mingliu.ttc"]
                } else {
                    &["/usr/share/fonts/opentype/noto/NotoSansCJKtc-Regular.otf", "/usr/share/fonts/noto-cjk/NotoSansCJKtc-Regular.otf"]
                };
                candidates.iter().map(std::path::PathBuf::from).find(|p| p.is_file())
            })
            .as_deref()
    }
    #[cfg(target_arch = "wasm32")]
    None
}

/// A script some interface languages are written in that egui's bundled faces lack: its ISO 15924
/// code (the craft-fonts face that carries it), its Unicode block, and where macOS, Windows and
/// Linux keep fonts for it, in order of preference. Fonts are never bundled; these are only looked
/// for where the OS or common packages put them.
pub struct UiScript {
    pub script: &'static str,
    block: std::ops::RangeInclusive<char>,
    macos: &'static [&'static str],
    windows: &'static [&'static str],
    linux: &'static [&'static str],
}

impl UiScript {
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    fn candidates(&self) -> &'static [&'static str] {
        if cfg!(target_os = "macos") {
            self.macos
        } else if cfg!(windows) {
            self.windows
        } else {
            self.linux
        }
    }
}

const ARABIC: UiScript = UiScript {
    script: "Arab",
    block: '\u{0600}'..='\u{06ff}',
    macos: &[
        "/System/Library/Fonts/GeezaPro.ttc",
        "/System/Library/Fonts/Supplemental/Geeza Pro.ttf",
        "/System/Library/Fonts/Supplemental/Al Nile.ttc",
        "/System/Library/Fonts/Supplemental/Baghdad.ttf",
    ],
    windows: &[
        "C:\\Windows\\Fonts\\segoeui.ttf",
        "C:\\Windows\\Fonts\\tahoma.ttf",
        "C:\\Windows\\Fonts\\trado.ttf",
        "C:\\Windows\\Fonts\\arabtype.ttf",
        "C:\\Windows\\Fonts\\arial.ttf",
    ],
    linux: &[
        "/usr/share/fonts/truetype/noto/NotoSansArabic-Regular.ttf",
        "/usr/share/fonts/noto/NotoSansArabic-Regular.ttf",
        "/usr/share/fonts/opentype/noto/NotoSansArabic-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoNaskhArabic-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/amiri/Amiri-Regular.ttf",
        "/usr/share/fonts/truetype/kacst/KacstOne.ttf",
    ],
};

const HEBREW: UiScript = UiScript {
    script: "Hebr",
    block: '\u{0590}'..='\u{05ff}',
    macos: &[
        "/System/Library/Fonts/ArialHB.ttc",
        "/System/Library/Fonts/Supplemental/Arial Hebrew.ttc",
        "/System/Library/Fonts/Supplemental/Raanana.ttc",
    ],
    windows: &["C:\\Windows\\Fonts\\segoeui.ttf", "C:\\Windows\\Fonts\\arial.ttf", "C:\\Windows\\Fonts\\tahoma.ttf", "C:\\Windows\\Fonts\\david.ttf"],
    linux: &[
        "/usr/share/fonts/truetype/noto/NotoSansHebrew-Regular.ttf",
        "/usr/share/fonts/noto/NotoSansHebrew-Regular.ttf",
        "/usr/share/fonts/google-noto/NotoSansHebrew-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/culmus/NachlieliCLM-Light.otf",
        "/usr/share/fonts/truetype/freefont/FreeSans.ttf",
    ],
};

const DEVANAGARI: UiScript = UiScript {
    script: "Deva",
    block: '\u{0900}'..='\u{097f}',
    macos: &[
        "/System/Library/Fonts/Kohinoor.ttc",
        "/System/Library/Fonts/Supplemental/Devanagari Sangam MN.ttc",
        "/System/Library/Fonts/Supplemental/DevanagariMT.ttc",
    ],
    windows: &[
        "C:\\Windows\\Fonts\\Nirmala.ttc",
        "C:\\Windows\\Fonts\\Nirmala.ttf",
        "C:\\Windows\\Fonts\\mangal.ttf",
        "C:\\Windows\\Fonts\\aparaj.ttf",
    ],
    linux: &[
        "/usr/share/fonts/truetype/noto/NotoSansDevanagari-Regular.ttf",
        "/usr/share/fonts/noto/NotoSansDevanagari-Regular.ttf",
        "/usr/share/fonts/google-noto/NotoSansDevanagari-Regular.ttf",
        "/usr/share/fonts/truetype/lohit-devanagari/Lohit-Devanagari.ttf",
        "/usr/share/fonts/lohit-devanagari/Lohit-Devanagari.ttf",
        "/usr/share/fonts/truetype/lohit-marathi/Lohit-Marathi.ttf",
        "/usr/share/fonts/truetype/freefont/FreeSans.ttf",
    ],
};

const BENGALI: UiScript = UiScript {
    script: "Beng",
    block: '\u{0980}'..='\u{09ff}',
    macos: &[
        "/System/Library/Fonts/KohinoorBangla.ttc",
        "/System/Library/Fonts/Supplemental/Bangla Sangam MN.ttc",
        "/System/Library/Fonts/Supplemental/Bangla MN.ttc",
    ],
    windows: &["C:\\Windows\\Fonts\\Nirmala.ttc", "C:\\Windows\\Fonts\\Nirmala.ttf", "C:\\Windows\\Fonts\\vrinda.ttf"],
    linux: &[
        "/usr/share/fonts/truetype/noto/NotoSansBengali-Regular.ttf",
        "/usr/share/fonts/noto/NotoSansBengali-Regular.ttf",
        "/usr/share/fonts/google-noto/NotoSansBengali-Regular.ttf",
        "/usr/share/fonts/truetype/lohit-bengali/Lohit-Bengali.ttf",
        "/usr/share/fonts/lohit-bengali/Lohit-Bengali.ttf",
        "/usr/share/fonts/truetype/freefont/FreeSans.ttf",
    ],
};

const TELUGU: UiScript = UiScript {
    script: "Telu",
    block: '\u{0c00}'..='\u{0c7f}',
    macos: &[
        "/System/Library/Fonts/KohinoorTelugu.ttc",
        "/System/Library/Fonts/Supplemental/Telugu Sangam MN.ttc",
        "/System/Library/Fonts/Supplemental/Telugu MN.ttc",
    ],
    windows: &["C:\\Windows\\Fonts\\Nirmala.ttc", "C:\\Windows\\Fonts\\Nirmala.ttf", "C:\\Windows\\Fonts\\gautami.ttf"],
    linux: &[
        "/usr/share/fonts/truetype/noto/NotoSansTelugu-Regular.ttf",
        "/usr/share/fonts/noto/NotoSansTelugu-Regular.ttf",
        "/usr/share/fonts/google-noto/NotoSansTelugu-Regular.ttf",
        "/usr/share/fonts/truetype/lohit-telugu/Lohit-Telugu.ttf",
        "/usr/share/fonts/lohit-telugu/Lohit-Telugu.ttf",
    ],
};

const THAI: UiScript = UiScript {
    script: "Thai",
    block: '\u{0e00}'..='\u{0e7f}',
    macos: &[
        "/System/Library/Fonts/Thonburi.ttc",
        "/System/Library/Fonts/Supplemental/Ayuthaya.ttf",
        "/System/Library/Fonts/Supplemental/Krungthep.ttf",
    ],
    windows: &["C:\\Windows\\Fonts\\LeelawUI.ttf", "C:\\Windows\\Fonts\\leelawad.ttf", "C:\\Windows\\Fonts\\tahoma.ttf"],
    linux: &[
        "/usr/share/fonts/truetype/noto/NotoSansThai-Regular.ttf",
        "/usr/share/fonts/noto/NotoSansThai-Regular.ttf",
        "/usr/share/fonts/google-noto/NotoSansThai-Regular.ttf",
        "/usr/share/fonts/opentype/tlwg/Loma.otf",
        "/usr/share/fonts/truetype/tlwg/Loma.ttf",
        "/usr/share/fonts/truetype/tlwg/Garuda.ttf",
    ],
};

const LAO: UiScript = UiScript {
    script: "Laoo",
    block: '\u{0e80}'..='\u{0eff}',
    macos: &["/System/Library/Fonts/Supplemental/Lao Sangam MN.ttf", "/System/Library/Fonts/Supplemental/LaoMN.ttc"],
    windows: &["C:\\Windows\\Fonts\\LeelawUI.ttf", "C:\\Windows\\Fonts\\leelawad.ttf", "C:\\Windows\\Fonts\\DokChamp.ttf"],
    linux: &[
        "/usr/share/fonts/truetype/noto/NotoSansLao-Regular.ttf",
        "/usr/share/fonts/noto/NotoSansLao-Regular.ttf",
        "/usr/share/fonts/google-noto/NotoSansLao-Regular.ttf",
        "/usr/share/fonts/truetype/lao/Phetsarath_OT.ttf",
        "/usr/share/fonts/truetype/fonts-lao/Phetsarath_OT.ttf",
    ],
};

const ETHIOPIC: UiScript = UiScript {
    script: "Ethi",
    block: '\u{1200}'..='\u{137f}',
    macos: &["/System/Library/Fonts/Kefa.ttc", "/System/Library/Fonts/Supplemental/Kefa.ttc"],
    windows: &["C:\\Windows\\Fonts\\Ebrima.ttf", "C:\\Windows\\Fonts\\nyala.ttf"],
    linux: &[
        "/usr/share/fonts/truetype/noto/NotoSansEthiopic-Regular.ttf",
        "/usr/share/fonts/noto/NotoSansEthiopic-Regular.ttf",
        "/usr/share/fonts/google-noto/NotoSansEthiopic-Regular.ttf",
        "/usr/share/fonts/truetype/abyssinica/AbyssinicaSIL-Regular.ttf",
        "/usr/share/fonts/truetype/freefont/FreeSerif.ttf",
    ],
};

const ARMENIAN: UiScript = UiScript {
    script: "Armn",
    block: '\u{0530}'..='\u{058f}',
    macos: &["/System/Library/Fonts/Supplemental/Mshtakan.ttc", "/System/Library/Fonts/Mshtakan.ttc"],
    windows: &["C:\\Windows\\Fonts\\segoeui.ttf", "C:\\Windows\\Fonts\\sylfaen.ttf", "C:\\Windows\\Fonts\\arial.ttf"],
    linux: &[
        "/usr/share/fonts/truetype/noto/NotoSansArmenian-Regular.ttf",
        "/usr/share/fonts/noto/NotoSansArmenian-Regular.ttf",
        "/usr/share/fonts/google-noto/NotoSansArmenian-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/freefont/FreeSans.ttf",
    ],
};

const MYANMAR: UiScript = UiScript {
    script: "Mymr",
    block: '\u{1000}'..='\u{109f}',
    macos: &["/System/Library/Fonts/Supplemental/Myanmar Sangam MN.ttc", "/System/Library/Fonts/Supplemental/Myanmar MN.ttc"],
    windows: &["C:\\Windows\\Fonts\\mmrtext.ttf"],
    linux: &[
        "/usr/share/fonts/truetype/noto/NotoSansMyanmar-Regular.ttf",
        "/usr/share/fonts/noto/NotoSansMyanmar-Regular.ttf",
        "/usr/share/fonts/google-noto/NotoSansMyanmar-Regular.ttf",
        "/usr/share/fonts/truetype/padauk/Padauk-Regular.ttf",
        "/usr/share/fonts/truetype/padauk/Padauk.ttf",
    ],
};

const THAANA: UiScript = UiScript {
    script: "Thaa",
    block: '\u{0780}'..='\u{07bf}',
    macos: &["/Library/Fonts/NotoSansThaana-Regular.ttf"],
    windows: &["C:\\Windows\\Fonts\\mvboli.ttf"],
    linux: &[
        "/usr/share/fonts/truetype/noto/NotoSansThaana-Regular.ttf",
        "/usr/share/fonts/noto/NotoSansThaana-Regular.ttf",
        "/usr/share/fonts/google-noto/NotoSansThaana-Regular.ttf",
        "/usr/share/fonts/truetype/freefont/FreeSerif.ttf",
    ],
};

const KHMER: UiScript = UiScript {
    script: "Khmr",
    block: '\u{1780}'..='\u{17ff}',
    macos: &["/System/Library/Fonts/Supplemental/Khmer Sangam MN.ttf", "/System/Library/Fonts/Supplemental/Khmer MN.ttc"],
    windows: &["C:\\Windows\\Fonts\\KhmerUI.ttf", "C:\\Windows\\Fonts\\daunpenh.ttf"],
    linux: &[
        "/usr/share/fonts/truetype/noto/NotoSansKhmer-Regular.ttf",
        "/usr/share/fonts/noto/NotoSansKhmer-Regular.ttf",
        "/usr/share/fonts/google-noto/NotoSansKhmer-Regular.ttf",
        "/usr/share/fonts/truetype/khmeros/KhmerOS.ttf",
        "/usr/share/fonts/truetype/khmeros-base/KhmerOS.ttf",
    ],
};

const SINHALA: UiScript = UiScript {
    script: "Sinh",
    block: '\u{0d80}'..='\u{0dff}',
    macos: &["/System/Library/Fonts/Supplemental/Sinhala Sangam MN.ttc", "/System/Library/Fonts/Supplemental/Sinhala MN.ttc"],
    windows: &["C:\\Windows\\Fonts\\Nirmala.ttc", "C:\\Windows\\Fonts\\Nirmala.ttf", "C:\\Windows\\Fonts\\iskpota.ttf"],
    linux: &[
        "/usr/share/fonts/truetype/noto/NotoSansSinhala-Regular.ttf",
        "/usr/share/fonts/noto/NotoSansSinhala-Regular.ttf",
        "/usr/share/fonts/google-noto/NotoSansSinhala-Regular.ttf",
        "/usr/share/fonts/truetype/lklug/lklug.ttf",
    ],
};

/// The interface languages that take a [`UiScript`] font, in the order of [`script_font`]'s cache.
const SCRIPT_LANGUAGES: [&str; 17] = ["he", "hi", "mr", "ne", "bn", "te", "th", "lo", "fa", "ur", "am", "hy", "my", "dv", "km", "si", "ps"];

/// The script `language`'s interface needs a font for, if it is one of [`SCRIPT_LANGUAGES`].
pub fn ui_script(language: &str) -> Option<&'static UiScript> {
    match language {
        "he" => Some(&HEBREW),
        "hi" | "mr" | "ne" => Some(&DEVANAGARI),
        "bn" => Some(&BENGALI),
        "te" => Some(&TELUGU),
        "th" => Some(&THAI),
        "lo" => Some(&LAO),
        "fa" | "ur" | "ps" => Some(&ARABIC),
        "am" => Some(&ETHIOPIC),
        "hy" => Some(&ARMENIAN),
        "my" => Some(&MYANMAR),
        "dv" => Some(&THAANA),
        "km" => Some(&KHMER),
        "si" => Some(&SINHALA),
        _ => None,
    }
}

/// The letters of `script` that `language`'s interface shows: its catalog and its own name.
fn script_letters(language: &str, script: &UiScript) -> std::collections::BTreeSet<char> {
    crate::i18n::LANGUAGES
        .iter()
        .filter(|l| l.code == language)
        .flat_map(|l| l.source.lines().filter(|line| !line.starts_with('#')).filter_map(|line| line.split('\t').nth(2)).chain([l.name]))
        .flat_map(str::chars)
        .filter(|c| script.block.contains(c))
        .collect()
}

/// An installed font for the script of `language`'s interface (עברית, हिन्दी, मराठी, नेपाली, বাংলা,
/// తెలుగు, ไทย, ລາວ, فارسی, اردو): the first of the script's candidates whose first face, the one
/// egui uses, has every letter of that script the interface shows. Checked once per language.
pub fn script_font(language: &str) -> Option<&'static std::path::Path> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        static FOUND: [std::sync::OnceLock<Option<std::path::PathBuf>>; SCRIPT_LANGUAGES.len()] =
            [const { std::sync::OnceLock::new() }; SCRIPT_LANGUAGES.len()];
        let found = FOUND.get(SCRIPT_LANGUAGES.iter().position(|l| *l == language)?)?;
        let script = ui_script(language)?;
        found
            .get_or_init(|| {
                let letters = script_letters(language, script);
                let covers = |p: &std::path::Path| {
                    read_capped(p, MAX_UI_FONT_BYTES)
                        .and_then(|bytes| draftcraft_fonts::ttf::faces(&std::sync::Arc::new(bytes)).into_iter().next())
                        .is_some_and(|face| letters.iter().all(|c| face.has_glyph(*c)))
                };
                script.candidates().iter().map(std::path::PathBuf::from).find(|p| covers(p))
            })
            .as_deref()
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = language;
        None
    }
}

/// Whether a face this build embedded from craft-fonts for the script of `language` has every
/// letter of it the interface shows (the Arabic face lacks two Pashto letters, for one). Checked
/// once per language.
fn embedded_covers(language: &str, script: &UiScript) -> bool {
    // Checked once per language and per set of faces: a face the web build downloads later can
    // change the answer ([`crate::web_fonts`]).
    static FOUND: std::sync::Mutex<std::collections::BTreeMap<String, (u64, bool)>> = std::sync::Mutex::new(std::collections::BTreeMap::new());
    if !SCRIPT_LANGUAGES.contains(&language) {
        return false;
    }
    let generation = crate::web_fonts::generation();
    let cached = FOUND.lock().ok().and_then(|found| found.get(language).copied());
    if let Some((at, covers)) = cached
        && at == generation
    {
        return covers;
    }
    let letters = script_letters(language, script);
    let covers = craft_fonts().into_iter().filter(|f| f.style == "Regular" && f.scripts.contains(&script.script)).any(|f| {
        draftcraft_fonts::ttf::faces(&std::sync::Arc::new(f.bytes.to_vec()))
            .into_iter()
            .next()
            .is_some_and(|face| letters.iter().all(|c| face.has_glyph(*c)))
    });
    if let Ok(mut found) = FOUND.lock() {
        found.insert(language.to_string(), (generation, covers));
    }
    covers
}

/// The craft-fonts faces this build embedded, then those the web build has downloaded
/// ([`crate::web_fonts`]; none on the desktop).
fn craft_fonts() -> Vec<&'static draftcraft_fonts::CraftFont> {
    draftcraft_fonts::CRAFT_FONTS.iter().chain(crate::web_fonts::faces()).collect()
}

/// Whether the interface in `current` shows the letters of `language`'s own name: only an
/// interface in the same script loads a font for it, so only there.
pub fn shows_script(language: &str, current: &str) -> bool {
    ui_script(language).is_some_and(|s| ui_script(current).is_some_and(|c| c.script == s.script)) && can_show(current) && can_show(language)
}

/// An installed font with Arabic glyphs, for the العربية interface; fonts are never bundled
/// (only looked for where the OS or common packages put them). Checked once.
pub fn arabic_font() -> Option<&'static std::path::Path> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        static FOUND: std::sync::OnceLock<Option<std::path::PathBuf>> = std::sync::OnceLock::new();
        FOUND.get_or_init(|| ARABIC.candidates().iter().map(std::path::PathBuf::from).find(|p| p.is_file())).as_deref()
    }
    #[cfg(target_arch = "wasm32")]
    None
}

/// The Tamil letters the Tamil interface shows: its catalog and its own name.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn tamil_letters() -> &'static std::collections::BTreeSet<char> {
    static LETTERS: std::sync::OnceLock<std::collections::BTreeSet<char>> = std::sync::OnceLock::new();
    LETTERS.get_or_init(|| {
        include_str!("i18n/ta.tsv")
            .lines()
            .filter(|line| !line.starts_with('#'))
            .filter_map(|line| line.split('\t').nth(2))
            .flat_map(str::chars)
            .chain("தமிழ்".chars())
            .filter(|c| ('\u{0b80}'..='\u{0bff}').contains(c))
            .collect()
    })
}

/// Whether `face` has every Tamil letter the Tamil interface shows (rejects malformed fonts and
/// faces without Tamil).
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn covers_tamil(face: &draftcraft_fonts::ttf::Face) -> bool {
    tamil_letters().iter().all(|c| face.has_glyph(*c))
}

/// An installed font with the Tamil letters, for the தமிழ் interface; fonts are never bundled
/// (only looked for where the OS or common packages put them). The file's first face, the one
/// egui uses, must have every Tamil letter the interface shows. Checked once.
pub fn tamil_font() -> Option<&'static std::path::Path> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        static FOUND: std::sync::OnceLock<Option<std::path::PathBuf>> = std::sync::OnceLock::new();
        FOUND
            .get_or_init(|| {
                let candidates: &[&str] = if cfg!(target_os = "macos") {
                    &[
                        "/System/Library/Fonts/Supplemental/Tamil Sangam MN.ttc",
                        "/System/Library/Fonts/Tamil Sangam MN.ttc",
                        "/System/Library/Fonts/Supplemental/Tamil MN.ttc",
                        "/System/Library/Fonts/Supplemental/InaiMathi-MN.ttc",
                    ]
                } else if cfg!(windows) {
                    &[
                        "C:\\Windows\\Fonts\\Nirmala.ttc",
                        "C:\\Windows\\Fonts\\Nirmala.ttf",
                        "C:\\Windows\\Fonts\\latha.ttf",
                        "C:\\Windows\\Fonts\\vijaya.ttf",
                    ]
                } else {
                    &[
                        "/usr/share/fonts/truetype/noto/NotoSansTamil-Regular.ttf",
                        "/usr/share/fonts/noto/NotoSansTamil-Regular.ttf",
                        "/usr/share/fonts/google-noto/NotoSansTamil-Regular.ttf",
                        "/usr/share/fonts/google-noto-vf/NotoSansTamil[wght].ttf",
                        "/usr/share/fonts/truetype/noto/NotoSansTamilUI-Regular.ttf",
                        "/usr/share/fonts/truetype/lohit-tamil/Lohit-Tamil.ttf",
                        "/usr/share/fonts/lohit-tamil/Lohit-Tamil.ttf",
                        "/usr/share/fonts/truetype/samyak-fonts/Samyak-Tamil.ttf",
                    ]
                };
                let covers = |p: &std::path::Path| {
                    read_capped(p, MAX_UI_FONT_BYTES)
                        .and_then(|bytes| draftcraft_fonts::ttf::faces(&std::sync::Arc::new(bytes)).into_iter().next())
                        .is_some_and(|face| covers_tamil(&face))
                };
                candidates.iter().map(std::path::PathBuf::from).find(|p| covers(p))
            })
            .as_deref()
    }
    #[cfg(target_arch = "wasm32")]
    None
}

/// Whether the interface in `language` shows the Tamil letters (தமிழ் in the language picker): only
/// the Tamil interface loads a Tamil font, so only it does.
pub fn shows_tamil(language: &str) -> bool {
    language == "ta" && can_show("ta")
}

/// An installed Japanese font, for Japanese names in a non-Chinese interface. Checked once.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn japanese_font() -> Option<&'static std::path::Path> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        static FOUND: std::sync::OnceLock<Option<std::path::PathBuf>> = std::sync::OnceLock::new();
        FOUND
            .get_or_init(|| {
                let candidates: &[&str] = if cfg!(target_os = "macos") {
                    &["/System/Library/Fonts/ヒラギノ角ゴシック W3.ttc", "/System/Library/Fonts/Hiragino Sans GB.ttc"]
                } else if cfg!(windows) {
                    &["C:\\Windows\\Fonts\\YuGothR.ttc", "C:\\Windows\\Fonts\\meiryo.ttc", "C:\\Windows\\Fonts\\msgothic.ttc"]
                } else {
                    &[
                        "/usr/share/fonts/opentype/ipafont-gothic/ipagp.ttf",
                        "/usr/share/fonts/truetype/fonts-japanese-gothic.ttf",
                        "/usr/share/fonts/ipa-pgothic/ipagp.ttf",
                        "/usr/share/fonts/vl-gothic/VL-PGothic-Regular.ttf",
                    ]
                };
                candidates.iter().map(std::path::PathBuf::from).find(|p| p.is_file())
            })
            .as_deref()
    }
    #[cfg(target_arch = "wasm32")]
    None
}

/// The Hangul letters the Korean interface shows: its catalog and its own name.
fn hangul_letters() -> &'static std::collections::BTreeSet<char> {
    static LETTERS: std::sync::OnceLock<std::collections::BTreeSet<char>> = std::sync::OnceLock::new();
    LETTERS.get_or_init(|| {
        include_str!("i18n/ko.tsv")
            .lines()
            .filter_map(|line| line.split('\t').nth(2))
            .flat_map(str::chars)
            .chain("한국어".chars())
            .filter(|c| matches!(c, '\u{1100}'..='\u{11ff}' | '\u{3130}'..='\u{318f}' | '\u{a960}'..='\u{a97f}' | '\u{ac00}'..='\u{d7ff}'))
            .collect()
    })
}

/// Whether `face` has every Hangul letter the Korean interface shows (rejects malformed fonts
/// and Chinese- or Japanese-only faces).
fn covers_hangul(face: &draftcraft_fonts::ttf::Face) -> bool {
    hangul_letters().iter().all(|c| face.has_glyph(*c))
}

/// The first face of a font file (the one egui uses) when it covers the Korean interface.
fn korean_face(bytes: std::sync::Arc<Vec<u8>>) -> Option<draftcraft_fonts::ttf::Face> {
    draftcraft_fonts::ttf::faces(&bytes).into_iter().find(covers_hangul)
}

/// Whether the CJK fonts [`install_fonts`] loads in every language already show Hangul (Noto Sans
/// CJK, Microsoft YaHei, PingFang do). Only asked about Korean, so other interfaces never read the
/// font twice. Checked once.
pub fn cjk_covers_hangul() -> bool {
    // Checked once per set of faces (a face the web build downloads can change it).
    static COVERS: std::sync::Mutex<Option<(u64, bool)>> = std::sync::Mutex::new(None);
    let generation = crate::web_fonts::generation();
    if let Some((at, covers)) = COVERS.lock().ok().and_then(|c| *c)
        && at == generation
    {
        return covers;
    }
    let covers = (|| {
        #[cfg(not(target_arch = "wasm32"))]
        {
            // egui uses a collection's first face, and each letter from the first font with it.
            let first_covers = |p: &std::path::Path| {
                read_capped(p, MAX_UI_FONT_BYTES)
                    .and_then(|bytes| draftcraft_fonts::ttf::faces(&std::sync::Arc::new(bytes)).into_iter().next())
                    .is_some_and(|face| covers_hangul(&face))
            };
            if cjk_font().is_some_and(first_covers) {
                return true;
            }
        }
        craft_fonts()
            .into_iter()
            .filter(|f| f.style == "Regular" && f.scripts.iter().any(|s| matches!(*s, "Jpan" | "Hans" | "Hant")))
            .any(|f| draftcraft_fonts::ttf::faces(&std::sync::Arc::new(f.bytes.to_vec())).first().is_some_and(covers_hangul))
    })();
    if let Ok(mut c) = COVERS.lock() {
        *c = Some((generation, covers));
    }
    covers
}

/// A Hangul font for the Korean interface when the CJK fonts don't cover it: a Korean face from
/// the optional craft-fonts input, else one installed where the OS or common packages put it.
/// Nothing is bundled or downloaded; without one the interface stays English. Only looked for
/// when Korean is asked about. Checked once; collections are scanned with the fonts crate's
/// face-count cap and reads are capped.
pub fn korean_font() -> Option<&'static draftcraft_fonts::ttf::Face> {
    static FOUND: std::sync::OnceLock<Option<draftcraft_fonts::ttf::Face>> = std::sync::OnceLock::new();
    // A Hangul face the web build downloaded after the first check ([`crate::web_fonts`]).
    static DOWNLOADED: std::sync::OnceLock<draftcraft_fonts::ttf::Face> = std::sync::OnceLock::new();
    let found = FOUND
        .get_or_init(|| {
            for font in draftcraft_fonts::CRAFT_FONTS.iter().filter(|f| f.scripts.iter().any(|s| matches!(*s, "Hang" | "Kore"))) {
                if font.bytes.len() as u64 > MAX_UI_FONT_BYTES {
                    continue;
                }
                if let Some(face) = korean_face(std::sync::Arc::new(font.bytes.to_vec())) {
                    return Some(face);
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let candidates: &[&str] = if cfg!(target_os = "macos") {
                    &[
                        "/System/Library/Fonts/AppleSDGothicNeo.ttc",
                        "/System/Library/Fonts/Supplemental/AppleGothic.ttf",
                        "/Library/Fonts/NanumGothic.ttf",
                    ]
                } else if cfg!(windows) {
                    &["C:\\Windows\\Fonts\\malgun.ttf", "C:\\Windows\\Fonts\\gulim.ttc"]
                } else {
                    &[
                        "/usr/share/fonts/truetype/nanum/NanumGothic.ttf",
                        "/usr/share/fonts/nanum/NanumGothic.ttf",
                        "/usr/share/fonts/opentype/noto/NotoSansCJKkr-Regular.otf",
                        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
                        "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
                        "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc",
                        "/usr/local/share/fonts/nanum/NanumGothic.ttf",
                        "/usr/local/share/fonts/noto/NotoSansCJK-Regular.ttc",
                    ]
                };
                for path in candidates {
                    if let Some(face) =
                        read_capped(std::path::Path::new(path), MAX_UI_FONT_BYTES).and_then(|bytes| korean_face(std::sync::Arc::new(bytes)))
                    {
                        return Some(face);
                    }
                }
            }
            None
        })
        .as_ref();
    if found.is_some() {
        return found;
    }
    if let Some(face) = DOWNLOADED.get() {
        return Some(face);
    }
    let face = crate::web_fonts::faces()
        .into_iter()
        .filter(|f| f.scripts.iter().any(|s| matches!(*s, "Hang" | "Kore")))
        .find_map(|f| korean_face(std::sync::Arc::new(f.bytes.to_vec())))?;
    Some(DOWNLOADED.get_or_init(|| face))
}

/// Whether the interface in `language` shows Hangul (the Korean name in the language picker):
/// in every language when the CJK fonts cover it, in a Korean interface with [`korean_font`].
pub fn shows_hangul(language: &str) -> bool {
    cjk_covers_hangul() || (language == "ko" && korean_font().is_some())
}

/// Whether the interface can show `language` without missing-glyph boxes: Chinese needs a font
/// with its glyphs (installed, or the CJK face this build embedded from craft-fonts), Korean a
/// font with Hangul, العربية an installed Arabic font or the embedded Arabic face, Tiếng Việt a
/// system interface font with its tone-marked letters ([`vietnamese_font`]), ქართული the
/// embedded Georgian face, தமிழ் an installed Tamil font ([`tamil_font`]) or the embedded Tamil face.
pub fn can_show(language: &str) -> bool {
    // Where the site serves the interface fonts (the web build, [`crate::web_fonts`]), they and
    // the embedded faces are the only ones: a page can't read the fonts installed on the computer.
    let installed = !crate::web_fonts::active();
    match language {
        "ko" => {
            if installed {
                shows_hangul("ko")
            } else {
                embedded_script("Hang") || embedded_script("Kore")
            }
        }
        "vi" => vietnamese_font().is_some(),
        "az" | "gn" => latin_font(language).is_some(),
        "ar" => (installed && arabic_font().is_some()) || embedded_script("Arab"),
        "ka" => embedded_script("Geor"),
        "ta" => (installed && tamil_font().is_some()) || embedded_script("Taml"),
        // 日本語: kana and kanji from an installed Japanese face or a CJK face that has kana.
        "ja" => (installed && (japanese_font().is_some() || cjk_font().is_some())) || embedded_script("Jpan"),
        l if l.starts_with("zh") => {
            (installed && (cjk_font().is_some() || traditional_chinese_font().is_some())) || embedded_script("Hans") || embedded_script("Hant")
        }
        // עברית, हिन्दी, मराठी, नेपाली, বাংলা, తెలుగు, ไทย, ລາວ, فارسی, اردو: an installed font for
        // the script ([`script_font`]) or the craft-fonts face that carries it.
        l => ui_script(l).is_none_or(|s| (installed && script_font(l).is_some()) || embedded_covers(l, s)),
    }
}

/// Whether a face this build embedded from craft-fonts carries `script` (ISO 15924). The web
/// build has no system fonts, so there the interface rides on the embedded faces alone; the
/// Korean gate already asks this way ([`korean_font`]) and Arabic and Chinese match it. Only a
/// build made with `CRAFT_FONTS_DIR` embeds any (`build.rs`), so the rest is unchanged.
fn embedded_script(script: &str) -> bool {
    any_script(craft_fonts(), script)
}

/// Whether any face of `faces` carries `script` (ISO 15924), the question [`embedded_script`]
/// asks of the faces this build embedded or downloaded.
fn any_script<'a>(faces: impl IntoIterator<Item = &'a draftcraft_fonts::CraftFont>, script: &str) -> bool {
    faces.into_iter().any(|f| f.style == "Regular" && f.scripts.contains(&script))
}

/// egui's visuals for `theme`, from its tokens (the black ones for the dark theme when `black`).
fn visuals(theme: Theme, black: bool) -> Visuals {
    let black = black && theme == Theme::Dark;
    let t = MODE_COLORS.with(Cell::get).over(if black { Tokens::BLACK } else { Tokens::of(theme) });
    let mut v = match theme {
        Theme::Dark => Visuals::dark(),
        Theme::Light => Visuals::light(),
    };
    v.panel_fill = t.panel;
    v.window_fill = t.chrome;
    v.extreme_bg_color = t.field;
    v.faint_bg_color = t.chrome_dark;
    v.override_text_color = Some(t.text);
    v.widgets.noninteractive.bg_fill = t.panel;
    v.widgets.noninteractive.fg_stroke.color = t.text;
    v.widgets.noninteractive.bg_stroke.color = t.border;
    v.widgets.inactive.bg_fill = t.control;
    v.widgets.inactive.weak_bg_fill = t.control;
    v.widgets.inactive.fg_stroke.color = t.text;
    v.widgets.hovered.bg_fill = t.control_hover;
    v.widgets.hovered.weak_bg_fill = t.control_hover;
    v.widgets.active.bg_fill = t.accent;
    v.widgets.active.weak_bg_fill = t.accent;
    v.selection.bg_fill = t.select_bg;
    v.window_stroke = egui::Stroke::new(1.0, t.border);
    let shadow = Color32::from_black_alpha(if theme == Theme::Dark { 90 } else { 40 });
    v.popup_shadow = egui::epaint::Shadow { offset: [0, 4], blur: 12, spread: 0, color: shadow };
    // Windows and menus with rounder corners and a soft shadow; controls with slightly round
    // corners and an accent edge on hover, the same in every window.
    v.window_shadow = egui::epaint::Shadow { offset: [0, 10], blur: 28, spread: 0, color: shadow };
    v.window_corner_radius = egui::CornerRadius::same(10);
    v.menu_corner_radius = egui::CornerRadius::same(8);
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = egui::CornerRadius::same(5);
    }
    v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, t.accent.gamma_multiply(0.55));
    v.widgets.open.bg_fill = t.control_hover;
    // The focused window's title bar is a darker strip (egui paints it with this fill), so every
    // window reads as a window: title above, content below.
    v.widgets.open.weak_bg_fill = t.chrome_dark;
    // Separators and frames a little softer than the controls' edges.
    v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, t.border.gamma_multiply(0.75));
    // Collapsing groups get a frame, like the cards of the settings windows.
    v.collapsing_header_frame = true;
    v
}

/// Install the styles of both themes and show `theme` (egui's own widgets, popups and menus
/// follow it; our own painting follows [`Tokens::get`]). `follow_system` is true for the
/// [`ThemePref::System`] choice, whose `theme` was resolved from the OS report.
/// The dark theme's visuals are the black palette's while [`set_black`] is on.
pub fn apply(ctx: &egui::Context, theme: Theme, follow_system: bool) {
    set_active(theme);
    ctx.set_visuals_of(Theme::Dark, visuals(Theme::Dark, black()));
    ctx.set_visuals_of(Theme::Light, visuals(Theme::Light, false));
    // A System choice keeps egui's own System preference: a concrete Light/Dark would pin the native
    // window appearance (winit then stops reporting OS changes) and the app would never follow again.
    ctx.set_theme(if follow_system { egui::ThemePreference::System } else { egui::ThemePreference::from(theme) });
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(6.0, 5.0);
        s.spacing.button_padding = egui::vec2(9.0, 4.0);
        s.spacing.interact_size.y = 22.0;
        s.spacing.window_margin = egui::Margin::same(12);
        s.spacing.menu_margin = egui::Margin::same(5);
        s.spacing.icon_width = 15.0;
        s.spacing.icon_width_inner = 9.0;
        // Window titles and headings: a little smaller and bolder than egui's 18 points.
        s.text_styles.insert(egui::TextStyle::Heading, egui::FontId::proportional(15.0));
        s.text_styles.insert(egui::TextStyle::Body, body());
        s.text_styles.insert(egui::TextStyle::Button, body());
        s.text_styles.insert(egui::TextStyle::Small, small());
        s.text_styles.insert(egui::TextStyle::Monospace, mono());
    });
}

#[cfg(test)]
mod tests {
    /// The system interface font loaded: the first installed one, and for Vietnamese the first
    /// installed one with its letters (a later one when the first lacks them).
    #[test]
    fn the_vietnamese_interface_takes_the_first_installed_font_with_its_letters() {
        let candidates = ["a.ttf", "b.ttf", "c.ttf", "d.ttf"];
        let installed = |p: &str| p != "a.ttf";
        let has_vietnamese = |p: &str| p == "c.ttf" || p == "d.ttf";
        assert_eq!(super::ui_font_choice(&candidates, false, installed, has_vietnamese), Some("b.ttf"));
        assert_eq!(super::ui_font_choice(&candidates, true, installed, has_vietnamese), Some("c.ttf"));
        assert_eq!(super::ui_font_choice(&candidates, true, installed, |_| false), None);
    }

    use draftcraft_fonts::CraftFont;

    /// A face shaped like `build.rs` writes them, with no font file (as in `draftcraft-fonts`).
    fn face(family: &'static str, scripts: &'static [&'static str]) -> CraftFont {
        CraftFont { family, style: "Regular", scripts, bytes: &[] }
    }

    fn families<'a>(faces: &[&'a CraftFont]) -> Vec<&'a str> {
        faces.iter().map(|f| f.family).collect()
    }

    #[test]
    fn korean_font_rejects_invalid_or_glyphless_files() {
        for bytes in [vec![], vec![0xff; 32], vec![0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]] {
            assert!(super::korean_face(std::sync::Arc::new(bytes)).is_none());
        }
    }

    /// The interface's own script leads the embedded faces it loads, and العربية adds its face.
    #[test]
    fn embedded_faces_lead_with_the_interfaces_own_script() {
        let japanese = face("BIZ UDPGothic", &["Jpan", "Latn"]);
        let chinese = face("Han Test Face", &["Hans", "Latn"]);
        let arabic = face("Noto Sans Arabic", &["Arab"]);
        let georgian = face("Noto Sans Georgian", &["Geor"]);
        let faces = [&japanese, &chinese, &arabic, &georgian];
        // Every interface reads CJK names, so both CJK faces load, the sans-serif face first.
        // The Georgian face loads in every interface too, after them: the picker shows ქართული.
        assert_eq!(families(&super::embedded_ui_faces(&faces, "en")), ["BIZ UDPGothic", "Han Test Face", "Noto Sans Georgian"]);
        // A Chinese interface takes the Han face first: a Japanese face lacks 图 园 测.
        assert_eq!(families(&super::embedded_ui_faces(&faces, "zh")), ["Han Test Face", "BIZ UDPGothic", "Noto Sans Georgian"]);
        // 繁體中文 takes a Traditional face first when there is one, else as Chinese (#33).
        let traditional = face("Hant Test Face", &["Hant", "Latn"]);
        let with_hant = [&japanese, &chinese, &traditional];
        assert_eq!(families(&super::embedded_ui_faces(&with_hant, "zh-TW")), ["Hant Test Face", "Han Test Face", "BIZ UDPGothic"]);
        assert_eq!(families(&super::embedded_ui_faces(&with_hant, "zh")), ["Han Test Face", "BIZ UDPGothic", "Hant Test Face"]);
        assert_eq!(families(&super::embedded_ui_faces(&faces, "zh-TW")), ["Han Test Face", "BIZ UDPGothic", "Noto Sans Georgian"]);
        // العربية adds the Arabic face, after the CJK ones egui's bundled faces have no glyphs for.
        assert_eq!(families(&super::embedded_ui_faces(&faces, "ar")), ["BIZ UDPGothic", "Han Test Face", "Noto Sans Georgian", "Noto Sans Arabic"]);
        assert_eq!(families(&super::embedded_ui_faces(&faces, "ka")), ["BIZ UDPGothic", "Han Test Face", "Noto Sans Georgian"]);
        // தமிழ் adds the Tamil face; no other interface loads it.
        let tamil = face("Noto Sans Tamil", &["Taml"]);
        let with_tamil = [&japanese, &chinese, &arabic, &georgian, &tamil];
        assert_eq!(
            families(&super::embedded_ui_faces(&with_tamil, "ta")),
            ["BIZ UDPGothic", "Han Test Face", "Noto Sans Georgian", "Noto Sans Tamil"]
        );
        for language in ["en", "ar", "ka", "zh"] {
            assert!(!families(&super::embedded_ui_faces(&with_tamil, language)).contains(&"Noto Sans Tamil"), "{language}");
        }
        // Another weight is a style of a face, not an interface face of its own.
        let bold = CraftFont { family: "BIZ UDPGothic", style: "Bold", scripts: &["Jpan"], bytes: &[] };
        assert!(super::embedded_ui_faces(&[&bold], "en").is_empty());
    }

    /// What the gate asks of the table: an embedded face of the script stands in for an installed
    /// font, which the web build never has. The default (no `CRAFT_FONTS_DIR`) table answers no,
    /// leaving the installed-font answer the gate had before.
    #[test]
    fn embedded_faces_answer_for_their_scripts() {
        let faces = [face("BIZ UDPGothic", &["Jpan", "Latn"]), face("Noto Sans Arabic", &["Arab"]), face("Noto Sans Georgian", &["Geor"])];
        assert!(super::any_script(&faces, "Jpan") && super::any_script(&faces, "Arab") && super::any_script(&faces, "Geor"));
        assert!(!super::any_script(&faces, "Hans") && !super::any_script(&faces, "Hant"));
        // A `Bold`-only face is not the interface's, and a script code is matched whole.
        let bold = CraftFont { family: "Some Han Bold", style: "Bold", scripts: &["Hans"], bytes: &[] };
        assert!(!super::any_script(&[bold], "Hans") && !super::any_script(&faces, "Ara"));
        assert!(!super::embedded_script("Hans") || super::can_show("zh"));
        // ქართული rides on the embedded Georgian face alone.
        assert_eq!(super::can_show("ka"), super::embedded_script("Geor"));
        // தமிழ் takes an installed Tamil font or the embedded Tamil face.
        assert!(super::any_script(&[face("Noto Sans Tamil", &["Taml"])], "Taml") && !super::any_script(&faces, "Taml"));
        assert_eq!(super::can_show("ta"), super::tamil_font().is_some() || super::embedded_script("Taml"));
        assert!(super::can_show("en") && super::can_show("uk"));
    }

    /// A Tamil font counts only when its first face has every Tamil letter the interface shows:
    /// the catalog's letters, its two-part and pre-base vowel signs and the language's own name
    /// among them.
    #[test]
    fn tamil_font_needs_every_letter_of_the_tamil_interface() {
        let letters = super::tamil_letters();
        assert!("தமிழ்".chars().chain(['ொ', 'ோ', 'ை']).all(|c| letters.contains(&c)), "{letters:?}");
        assert!(letters.iter().all(|c| ('\u{0b80}'..='\u{0bff}').contains(c)));
        for bytes in [vec![], vec![0xff; 32]] {
            assert!(draftcraft_fonts::ttf::faces(&std::sync::Arc::new(bytes)).first().is_none_or(|f| !super::covers_tamil(f)));
        }
        if let Some(path) = super::tamil_font() {
            let face = std::fs::read(path).ok().and_then(|bytes| draftcraft_fonts::ttf::faces(&std::sync::Arc::new(bytes)).into_iter().next());
            assert!(face.is_some_and(|f| super::covers_tamil(&f)), "{}", path.display());
        }
    }

    /// With the craft-fonts Georgian face (release and web builds), every Mkhedruli letter and the
    /// picker's ქართული render in both families, in a Georgian and in an English interface.
    #[test]
    fn embedded_georgian_face_covers_the_alphabet_in_every_interface() {
        if !super::embedded_script("Geor") {
            return;
        }
        let letters: Vec<char> = ('ა'..='ჰ').chain("ქართული".chars()).collect();
        for language in ["ka", "en"] {
            let ctx = egui::Context::default();
            super::install_fonts(&ctx, language);
            let mut output = ctx.run_ui(Default::default(), |_| {});
            output.textures_delta.clear();
            ctx.fonts_mut(|view| {
                for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                    for c in &letters {
                        assert!(view.has_glyph(&egui::FontId::new(12.0, family.clone()), *c), "{language}: missing Georgian glyph {c} in {family:?}");
                    }
                }
            });
        }
    }
}
