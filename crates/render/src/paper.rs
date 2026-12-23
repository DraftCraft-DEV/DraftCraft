//! Paper sizes and the layout sheet (paper rectangle, printable area) for paper space.
//!
//! Paper-space units are millimetres in metric drawings (`MEASUREMENT` = 1) and on layouts whose
//! page setup is in millimetres, and inches otherwise. A layout read from a file may place the
//! paper off the paper-space origin: its lower-left corner sits at the layout limits (or, when
//! those do not match the paper, at the negative of the paper image origin less the margins).
//!
//! A plot of a window, the display or the extents is placed on the printable area ([`place`]),
//! centred or at the plot offset, and clipped to the plot area ([`plot_area`]). `plot_area` and
//! its tests are adapted from storytold/cadcraft#3969 (merge storytold/cadcraft@f792c5cc, commit
//! storytold/cadcraft@f64846dd) and storytold/cadcraft#4103 (merge storytold/cadcraft@377ba497,
//! commits storytold/cadcraft@e29357ac and storytold/cadcraft@317a5a86); MIT OR Apache-2.0,
//! "ArtCraft Team and the CADCraft contributors". Changed for DraftCraft: a layout's window is in
//! paper units and lands on the sheet laid out from its lower-left corner (`Sheet::at_origin`).

use draftcraft_doc::{Drawing, PageSetup};
use draftcraft_geom::{Bounds2, Vec2};

/// Maximum model-space plot offset accepted by the PLOT command, in millimetres.
pub const MAX_PLOT_OFFSET_MM: f64 = 100_000.0;

/// A standard paper size (portrait: `width_mm <= height_mm`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaperSize {
    /// Canonical media name, as shown in page setup.
    pub name: &'static str,
    /// Short names accepted by commands (`A4`, `Letter`, `ANSI B`…).
    pub aliases: &'static [&'static str],
    pub width_mm: f64,
    pub height_mm: f64,
    /// Inch-based (ANSI/ARCH) rather than ISO.
    pub imperial: bool,
}

const fn iso(name: &'static str, aliases: &'static [&'static str], w: f64, h: f64) -> PaperSize {
    PaperSize { name, aliases, width_mm: w, height_mm: h, imperial: false }
}
const fn inch(name: &'static str, aliases: &'static [&'static str], w: f64, h: f64) -> PaperSize {
    PaperSize { name, aliases, width_mm: w * 25.4, height_mm: h * 25.4, imperial: true }
}

/// Common ISO (A0–A6, B0–B5) and ANSI/ARCH sheet sizes (ISO 216, ANSI/ASME Y14.1).
pub const PAPER_SIZES: &[PaperSize] = &[
    iso("ISO A0 (841.00 x 1189.00 MM)", &["A0", "ISO A0"], 841.0, 1189.0),
    iso("ISO A1 (594.00 x 841.00 MM)", &["A1", "ISO A1"], 594.0, 841.0),
    iso("ISO A2 (420.00 x 594.00 MM)", &["A2", "ISO A2"], 420.0, 594.0),
    iso("ISO A3 (297.00 x 420.00 MM)", &["A3", "ISO A3"], 297.0, 420.0),
    iso("ISO A4 (210.00 x 297.00 MM)", &["A4", "ISO A4"], 210.0, 297.0),
    iso("ISO A5 (148.00 x 210.00 MM)", &["A5", "ISO A5"], 148.0, 210.0),
    iso("ISO A6 (105.00 x 148.00 MM)", &["A6", "ISO A6"], 105.0, 148.0),
    iso("ISO B0 (1000.00 x 1414.00 MM)", &["B0", "ISO B0"], 1000.0, 1414.0),
    iso("ISO B1 (707.00 x 1000.00 MM)", &["B1", "ISO B1"], 707.0, 1000.0),
    iso("ISO B2 (500.00 x 707.00 MM)", &["B2", "ISO B2"], 500.0, 707.0),
    iso("ISO B3 (353.00 x 500.00 MM)", &["B3", "ISO B3"], 353.0, 500.0),
    iso("ISO B4 (250.00 x 353.00 MM)", &["B4", "ISO B4"], 250.0, 353.0),
    iso("ISO B5 (176.00 x 250.00 MM)", &["B5", "ISO B5"], 176.0, 250.0),
    inch("ANSI A (8.50 x 11.00 Inches)", &["ANSI A", "Letter", "A-size"], 8.5, 11.0),
    inch("Legal (8.50 x 14.00 Inches)", &["Legal"], 8.5, 14.0),
    inch("ANSI B (11.00 x 17.00 Inches)", &["ANSI B", "Tabloid", "Ledger", "B-size"], 11.0, 17.0),
    inch("ANSI C (17.00 x 22.00 Inches)", &["ANSI C", "C-size"], 17.0, 22.0),
    inch("ANSI D (22.00 x 34.00 Inches)", &["ANSI D", "D-size"], 22.0, 34.0),
    inch("ANSI E (34.00 x 44.00 Inches)", &["ANSI E", "E-size"], 34.0, 44.0),
    inch("ARCH A (9.00 x 12.00 Inches)", &["ARCH A"], 9.0, 12.0),
    inch("ARCH B (12.00 x 18.00 Inches)", &["ARCH B"], 12.0, 18.0),
    inch("ARCH C (18.00 x 24.00 Inches)", &["ARCH C"], 18.0, 24.0),
    inch("ARCH D (24.00 x 36.00 Inches)", &["ARCH D"], 24.0, 36.0),
    inch("ARCH E1 (30.00 x 42.00 Inches)", &["ARCH E1"], 30.0, 42.0),
    inch("ARCH E (36.00 x 48.00 Inches)", &["ARCH E"], 36.0, 48.0),
];

impl PaperSize {
    /// Margins (left, bottom, right, top; mm) of the printable area the built-in plot devices
    /// give this size: 5 mm on ISO sheets, a quarter inch on inch sheets.
    pub fn margins_mm(&self) -> [f64; 4] {
        if self.imperial { [6.35; 4] } else { [5.0; 4] }
    }
}

/// Look up a paper size by canonical name or alias (case- and space-insensitive).
pub fn paper_size(name: &str) -> Option<&'static PaperSize> {
    let norm = |s: &str| s.chars().filter(|c| !c.is_whitespace() && *c != '_' && *c != '-').collect::<String>().to_ascii_lowercase();
    let n = norm(name);
    if n.is_empty() {
        return None;
    }
    PAPER_SIZES.iter().find(|p| norm(p.name) == n || p.aliases.iter().any(|a| norm(a) == n))
}

/// Millimetres per paper-space unit for a drawing (1 for metric, 25.4 for imperial).
pub fn paper_unit_mm(d: &Drawing) -> f64 {
    if d.header.i64("MEASUREMENT", 0) == 1 { 1.0 } else { 25.4 }
}

/// Millimetres per paper-space unit on a layout with page setup `page`: millimetres when the
/// page says so (plot paper units mm), else as the drawing's MEASUREMENT says. Drawings from
/// AutoCAD often have MEASUREMENT 0 with layouts in millimetres (#1058).
pub fn page_unit_mm(d: &Drawing, page: &PageSetup) -> f64 {
    if page.paper_mm { 1.0 } else { paper_unit_mm(d) }
}

/// Millimetres per paper-space unit on the layout holding the paper-space entity `h` (the
/// drawing's when no layout holds it).
pub fn unit_mm_of(d: &Drawing, h: draftcraft_doc::Handle) -> f64 {
    d.layouts.iter().find(|l| l.entities.contains(h)).map_or_else(|| paper_unit_mm(d), |l| page_unit_mm(d, &l.page))
}

/// The paper sheet of a layout, in paper-space units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sheet {
    /// Sheet size (already rotated for landscape). The sheet spans `origin..origin + size`.
    pub size: Vec2,
    /// Printable area (inside the margins).
    pub printable: Bounds2,
    /// Millimetres per paper-space unit.
    pub unit_mm: f64,
    /// The paper's lower-left corner in paper space.
    pub origin: Vec2,
}

impl Sheet {
    pub fn bounds(&self) -> Bounds2 {
        Bounds2::new(self.origin, self.origin + self.size)
    }
    /// The same sheet with its lower-left corner at 0,0: the page a placed plot (a window, the
    /// display, the extents or model space) is laid out on.
    pub fn at_origin(&self) -> Sheet {
        let o = self.origin;
        Sheet { printable: Bounds2 { min: self.printable.min - o, max: self.printable.max - o }, origin: Vec2::ZERO, ..*self }
    }
    /// The sheet for a page setup in a drawing whose paper units are `unit_mm` millimetres.
    pub fn from_page(page: &PageSetup, unit_mm: f64) -> Sheet {
        let sane = |v: f64, d: f64| if v.is_finite() && v > 0.0 { v.min(100_000.0) } else { d };
        let w = sane(page.width_mm, 215.9);
        let h = sane(page.height_mm, 279.4);
        let (w, h) = if page.landscape { (w.max(h), w.min(h)) } else { (w.min(h), w.max(h)) };
        let u = if unit_mm.is_finite() && unit_mm > 0.0 { unit_mm } else { 1.0 };
        let size = Vec2::new(w / u, h / u);
        // Margins: left, bottom, right, top (DXF group codes 40..43). Rotate for landscape so
        // they stay with the physical media after the width/height swap above.
        let raw = page.margins_mm.map(|v| if v.is_finite() && v >= 0.0 { v } else { 0.0 });
        let [ml, mb, mr, mt] = raw;
        let (l_mm, b_mm, r_mm, t_mm) = if page.landscape { (mt, ml, mb, mr) } else { (ml, mb, mr, mt) };
        let (l, b, r, t) = (l_mm / u, b_mm / u, r_mm / u, t_mm / u);
        let printable = if l + r < size.x && b + t < size.y {
            Bounds2::new(Vec2::new(l, b), Vec2::new(size.x - r, size.y - t))
        } else {
            Bounds2::new(Vec2::ZERO, size)
        };
        Sheet { size, printable, unit_mm: u, origin: Vec2::ZERO }
    }
}

/// The sheet of a named layout (`None` if there is no such layout).
pub fn sheet(d: &Drawing, layout: &str) -> Option<Sheet> {
    let l = d.layouts.iter().find(|l| l.name == layout).or_else(|| d.layout(layout))?;
    Some(sheet_for(d, &l.name, &l.page))
}

/// The sheet of `page` as placed by the layout `layout`: the paper's lower-left corner where the
/// file placed it. A layout authored here (no image origin and no limits) stays at the origin.
pub fn sheet_for(d: &Drawing, layout: &str, page: &PageSetup) -> Sheet {
    let u = page_unit_mm(d, page);
    let mut s = Sheet::from_page(page, u);
    // Paper image origin, in page units; None means a page DraftCraft made (render at origin).
    let image_origin = page.image_origin;
    // Limits from the layout, if they look like the paper (within half a mm per side).
    let limits_match_sheet = |lo: Vec2, hi: Vec2| {
        let near = |a: f64, b: f64| (a - b).abs() <= 0.5 / u;
        near(hi.x - lo.x, s.size.x) && near(hi.y - lo.y, s.size.y)
    };
    // Prefer layout limits when they match the paper size.
    let origin_from_limits = d
        .layouts
        .iter()
        .find(|l| l.name.eq_ignore_ascii_case(layout))
        .and_then(|l| l.limits.and_then(|(lo, hi)| if limits_match_sheet(lo, hi) { Some(lo) } else { None }));
    let origin = if let Some(o) = origin_from_limits {
        o
    } else if let Some(io) = image_origin {
        // Offset by the negative image origin less margins (left/bottom).
        let [l, b, _, _] = page.margins_mm;
        Vec2::ZERO - io / u - Vec2::new(l / u, b / u)
    } else {
        // A layout authored here: keep the paper at the origin.
        Vec2::ZERO
    };
    // Guard against hostile values: keep the default-at-origin sheet if origin is not sane.
    if !(origin.x.is_finite() && origin.y.is_finite()) || origin.x.abs() > 1.0e12 || origin.y.abs() > 1.0e12 {
        return s;
    }
    s.origin = origin;
    // Move the printable area by the same offset.
    s.printable = Bounds2::new(s.printable.min + origin, s.printable.max + origin);
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookup_and_sheet() {
        assert_eq!(paper_size("a4").map(|p| p.width_mm), Some(210.0));
        assert_eq!(paper_size("ansi b").map(|p| p.height_mm), Some(17.0 * 25.4));
        assert_eq!(paper_size("Letter").map(|p| p.name), Some("ANSI A (8.50 x 11.00 Inches)"));
        assert!(paper_size("").is_none());
        assert!(paper_size("nope").is_none());
        let page = PageSetup { width_mm: 210.0, height_mm: 297.0, margins_mm: [5.0; 4], landscape: true, ..PageSetup::default() };
        let s = Sheet::from_page(&page, 1.0);
        assert_eq!(s.size, Vec2::new(297.0, 210.0));
        assert_eq!(s.printable, Bounds2::new(Vec2::new(5.0, 5.0), Vec2::new(292.0, 205.0)));
        let hostile = PageSetup { width_mm: f64::NAN, height_mm: -1.0, margins_mm: [1e9; 4], ..PageSetup::default() };
        let s = Sheet::from_page(&hostile, 0.0);
        assert!(s.size.x > 0.0 && s.printable == s.bounds());
    }
}

/// What a layout's saved page setup says about how to plot it, for a plot that was not given the
/// matching options (#2493): the plot window, whether to scale to fit, the saved scale, and
/// centring or the plot offset.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SavedPlot {
    /// The plot window, when the plot area is "window" and its corners are a real box, or when
    /// it is "display" and the caller knows what the layout shows ([`saved_plot_showing`]).
    /// Paper units on a layout.
    pub window: Option<Bounds2>,
    /// The plot area is "extents": the extents are placed on the printable area like a window.
    pub extents: bool,
    /// Scale to fit the window (or the extents) on the printable area.
    pub fit: bool,
    /// The saved plot scale, paper units per drawing unit, when it isn't scale to fit or 1:1.
    pub scale: Option<f64>,
    /// Centre the plot on the printable area.
    pub center: bool,
    /// The plot offset from the printable area's lower-left corner, in millimetres, used when
    /// the plot is not centred, and always for a "layout" plot area (DXF groups 46 and 47).
    pub offset_mm: [f64; 2],
}

impl SavedPlot {
    /// The plot is placed on the printable area (a window, the display or the extents), so
    /// centring applies, and the plot offset when it is not centred. A "layout" plot area is never
    /// centred: it prints the sheet where it is, moved by the plot offset ([`place_sheet`]).
    pub fn placed(&self) -> bool {
        self.window.is_some() || self.extents
    }
}

/// The saved plot settings of `page`. A layout plotted over its whole sheet ("layout" plot area)
/// has nothing to fit, so scale to fit only counts for a window, the display or the extents.
///
/// The "display" plot area plots what the layout shows when it is plotted, as AutoCAD does, not
/// the corners in the page setup: a file from AutoCAD keeps there whatever window was last
/// picked, or zeros. Here the display is not known, so it plots the sheet; a caller that knows
/// what the layout shows asks [`saved_plot_showing`].
pub fn saved_plot(page: &PageSetup) -> SavedPlot {
    saved_plot_showing(page, None)
}

/// [`saved_plot`], with `display` the rectangle the layout shows now (paper units), plotted when
/// the plot area is "display". Without one, or with one that is not a box, a "display" plot
/// area plots the sheet.
pub fn saved_plot_showing(page: &PageSetup, display: Option<Bounds2>) -> SavedPlot {
    let [x1, y1, x2, y2] = page.plot_window;
    let area = page.plot_area.to_ascii_lowercase();
    let window = match area.as_str() {
        "window" => [x1, y1, x2, y2].iter().all(|v| v.is_finite()).then(|| Bounds2::new(Vec2::new(x1, y1), Vec2::new(x2, y2))),
        "display" => display.filter(|w| w.min.is_finite() && w.max.is_finite()),
        _ => None,
    }
    .filter(|w| w.width() > 0.0 && w.height() > 0.0);
    let extents = area == "extents";
    let fit = page.scale_to_fit && (window.is_some() || extents);
    let scale = Some(page.scale).filter(|s| !page.scale_to_fit && s.is_finite() && *s > 0.0 && (*s - 1.0).abs() > 1e-9);
    SavedPlot { window, extents, fit, scale, center: page.center, offset_mm: sane_offset(page.plot_offset_mm) }
}

/// What the layout `layout` shows, from its saved paper-space view (centre and height) with the
/// sheet's proportions: the "display" a plot without a session's view plots. `None` when the
/// layout has no saved view (a file from AutoCAD), or it is not a box.
pub fn layout_view_rect(d: &Drawing, layout: &str) -> Option<Bounds2> {
    let l = d.layouts.iter().find(|l| l.name == layout).or_else(|| d.layout(layout))?;
    let (center, height) = l.view?;
    let size = sheet_for(d, &l.name, &l.page).size;
    let aspect = size.x / size.y;
    let half = Vec2::new(height * aspect / 2.0, height / 2.0);
    let r = Bounds2 { min: center - half, max: center + half };
    (aspect.is_finite() && aspect > 0.0 && r.min.is_finite() && r.max.is_finite() && r.width() > 0.0 && r.height() > 0.0).then_some(r)
}

/// A plot offset in millimetres with values that are not finite or past
/// [`MAX_PLOT_OFFSET_MM`] read as 0.
pub fn sane_offset(offset_mm: [f64; 2]) -> [f64; 2] {
    offset_mm.map(|v| if v.is_finite() && v.abs() <= MAX_PLOT_OFFSET_MM { v } else { 0.0 })
}

/// Where a placed plot puts the box `b` (a window or the extents) on `sheet`: the drawing point
/// `from` lands on the paper point `to` (`p' = (p - from) * s + to`). Centred, the box's centre
/// goes to the printable area's; otherwise its lower-left corner goes to the printable area's
/// lower-left corner moved by `offset_mm`. The PDF plot, the PNG plot and the preview all place
/// a plot this way.
pub fn place(b: &Bounds2, sheet: &Sheet, center: bool, offset_mm: [f64; 2]) -> (Vec2, Vec2) {
    let from = if b.is_empty() {
        Vec2::ZERO
    } else if center {
        b.center()
    } else {
        b.min
    };
    let to = if center {
        sheet.printable.center()
    } else {
        let u = if sheet.unit_mm.is_finite() && sheet.unit_mm > 0.0 { sheet.unit_mm } else { 1.0 };
        let [x, y] = sane_offset(offset_mm);
        sheet.printable.min + Vec2::new(x / u, y / u)
    };
    (from, to)
}

/// Where a "layout" plot area puts the sheet `sheet` (laid out where the layout places it): the
/// layout point `from` lands on the page point `to` (`p' = (p - from) * s + to`, the page's
/// lower-left corner at 0,0). Fitted (`fit` is the box fitted), the box's centre goes to the
/// printable area's centre; otherwise the plot is scaled from the printable area's lower-left
/// corner, which stays where it is, so at 1:1 the sheet prints where it is and at 1:2 at half its
/// size from that corner, as AutoCAD scales a Layout plot. Either way the plot offset
/// (`offset_mm`, millimetres) then moves it: AutoCAD never centres a Layout plot area ("Center
/// the plot" is unavailable for it) but keeps its X and Y offsets. The PDF plot, the PNG plot and
/// the preview all place a Layout plot this way.
pub fn place_sheet(sheet: &Sheet, fit: Option<&Bounds2>, offset_mm: [f64; 2]) -> (Vec2, Vec2) {
    let local = sheet.at_origin();
    let u = if sheet.unit_mm.is_finite() && sheet.unit_mm > 0.0 { sheet.unit_mm } else { 1.0 };
    let [x, y] = sane_offset(offset_mm);
    let by = Vec2::new(x / u, y / u);
    match fit {
        Some(b) => (if b.is_empty() { Vec2::ZERO } else { b.center() }, local.printable.center() + by),
        None => (sheet.printable.min, local.printable.min + by),
    }
}

/// The area a placed plot shows, in paper units: the printable area, cut to the plot window when
/// there is one (`window`, then the mapping `p' = (p - from) * s + to`). A window plot is clipped
/// to the window, so what lies outside it never reaches the sheet even when the window's shape
/// leaves paper to spare. A window placed off the printable area gives an empty area, and so does
/// a mapping that puts a window corner at a point that is not finite.
/// The PDF plot, the PNG plot and the preview all take their clip from here.
///
/// Ported from storytold/cadcraft#3969 (storytold/cadcraft@f64846dd by @jayzed80: window plots
/// clip to the window) and storytold/cadcraft#4103 (storytold/cadcraft@e29357ac: one function
/// for the PDF plot, the PNG plot and the preview; storytold/cadcraft@317a5a86: a scale that is
/// not a number shows nothing); MIT OR Apache-2.0,
/// "ArtCraft Team and the CADCraft contributors".
pub fn plot_area(printable: &Bounds2, window: Option<(&Bounds2, Vec2, f64, Vec2)>) -> Bounds2 {
    let Some((w, from, s, to)) = window else { return *printable };
    let (a, b) = ((w.min - from) * s + to, (w.max - from) * s + to);
    // A corner that is not finite: an empty area at the printable corner. Asked of the corners
    // before they are cut to the printable area, because `min` and `max` drop a NaN and would
    // leave the whole printable area.
    if !(a.is_finite() && b.is_finite()) {
        return Bounds2 { min: printable.min, max: printable.min };
    }
    let min = a.min(b).max(printable.min);
    let max = a.max(b).min(printable.max);
    // No overlap: `max` falls below `min` on an axis; raised to `min`, it leaves an empty area
    // there. Either way nothing is drawn.
    Bounds2 { min, max: max.max(min) }
}

#[cfg(test)]
mod plot_area_tests {
    use super::*;

    fn printable() -> Bounds2 {
        Bounds2 { min: Vec2::new(10.0, 10.0), max: Vec2::new(287.0, 200.0) }
    }

    /// The plot area of the window from `min` to `max`, placed at scale `s` with no offset.
    fn area(min: (f64, f64), max: (f64, f64), s: f64) -> Bounds2 {
        let w = Bounds2 { min: Vec2::new(min.0, min.1), max: Vec2::new(max.0, max.1) };
        plot_area(&printable(), Some((&w, Vec2::ZERO, s, Vec2::ZERO)))
    }

    #[test]
    fn a_window_cuts_the_printable_area_to_its_part_of_it() {
        let p = printable();
        assert_eq!(plot_area(&p, None), p, "no window: the printable area");
        let inside = area((50.0, 50.0), (100.0, 80.0), 1.0);
        assert_eq!(inside, Bounds2 { min: Vec2::new(50.0, 50.0), max: Vec2::new(100.0, 80.0) }, "a window on the printable area: the window");
        let partly = area((-50.0, 50.0), (100.0, 500.0), 1.0);
        assert!(p.contains_box(&partly), "a window partly off it stays on the printable area: {partly:?}");
        assert!(partly.width() > 0.0 && partly.width() < p.width(), "cut on the left: {partly:?}");
        assert!(partly.height() > 0.0 && partly.height() < p.height(), "cut at the top: {partly:?}");
    }

    #[test]
    fn nothing_is_shown_for_a_window_off_the_sheet_or_a_scale_that_is_not_finite() {
        for (min, max, s) in
            [((300.0, 50.0), (400.0, 80.0), 1.0), ((50.0, 50.0), (100.0, 80.0), f64::NAN), ((50.0, 50.0), (100.0, 80.0), f64::INFINITY)]
        {
            let a = area(min, max, s);
            assert!(a.min.is_finite() && a.max.is_finite(), "window {min:?}..{max:?} at scale {s}: {a:?}");
            assert!(a.width() == 0.0 || a.height() == 0.0, "window {min:?}..{max:?} at scale {s} shows {a:?}");
        }
    }
}

#[cfg(test)]
mod saved_plot_tests {
    use super::*;

    fn page(area: &str) -> PageSetup {
        PageSetup { plot_area: area.into(), plot_window: [10.0, 20.0, 110.0, 70.0], scale_to_fit: true, center: true, ..PageSetup::default() }
    }

    /// Every plot area but Layout is placed on the printable area, so centring applies to it.
    #[test]
    fn every_area_but_layout_is_placed() {
        let w = Bounds2::new(Vec2::new(10.0, 20.0), Vec2::new(110.0, 70.0));
        assert_eq!(saved_plot(&page("window")).window, Some(w));
        let ext = saved_plot(&page("extents"));
        assert!(ext.extents && ext.window.is_none() && ext.fit && ext.center);
        for area in ["window", "extents"] {
            assert!(saved_plot(&page(area)).placed(), "{area}");
        }
        // The display is what the layout shows when it is plotted, given by the caller.
        let shown = Bounds2::new(Vec2::new(-5.0, 0.0), Vec2::new(300.0, 200.0));
        let display = saved_plot_showing(&page("Display"), Some(shown));
        assert!(display.placed() && display.window == Some(shown), "{display:?}");
        assert_eq!(saved_plot_showing(&page("window"), Some(shown)).window, Some(w), "a window plots its own corners");
        let sheet = saved_plot(&page("layout"));
        assert!(!sheet.placed() && !sheet.fit, "a layout plot prints the sheet where it is");
        // Hostile offsets read as none.
        let p = PageSetup { plot_offset_mm: [f64::NAN, 1e300], ..page("extents") };
        assert_eq!(saved_plot(&p).offset_mm, [0.0, 0.0]);
        let p = PageSetup { plot_offset_mm: [12.5, -3.0], ..page("extents") };
        assert_eq!(saved_plot(&p).offset_mm, [12.5, -3.0]);
    }

    /// The corners a page setup keeps for "display" are not what the layout shows: a file from
    /// AutoCAD keeps the last window picked there, or zeros. Without the display, the sheet.
    #[test]
    fn the_display_is_never_read_from_the_stored_corners() {
        for corners in [[10.0, 20.0, 110.0, 70.0], [0.0; 4], [f64::NAN, 0.0, 1.0, f64::INFINITY]] {
            let p = PageSetup { plot_window: corners, ..page("display") };
            let saved = saved_plot(&p);
            assert!(saved.window.is_none() && !saved.placed() && !saved.fit, "{corners:?}: {saved:?}");
        }
        let flat = Bounds2::new(Vec2::new(0.0, 0.0), Vec2::new(10.0, 0.0));
        let nan = Bounds2 { min: Vec2::new(f64::NAN, 0.0), max: Vec2::new(1.0, 1.0) };
        for shown in [flat, nan] {
            assert!(saved_plot_showing(&page("display"), Some(shown)).window.is_none(), "{shown:?}");
        }
    }

    /// A layout's saved paper view is its display, with the sheet's proportions; none without one.
    #[test]
    fn a_layouts_saved_view_is_its_display() {
        let mut d = Drawing::new_metric();
        let mut l = draftcraft_doc::Layout::new("L", 1);
        l.page = PageSetup { width_mm: 210.0, height_mm: 297.0, margins_mm: [0.0; 4], landscape: true, ..PageSetup::default() };
        d.layouts.push(l);
        assert_eq!(layout_view_rect(&d, "L"), None, "no saved view");
        assert_eq!(layout_view_rect(&d, "Nope"), None);
        let set = |d: &mut Drawing, v: (Vec2, f64)| {
            if let Some(l) = d.layouts.iter_mut().find(|l| l.name == "L") {
                l.view = Some(v);
            }
        };
        set(&mut d, (Vec2::new(100.0, 50.0), 42.0));
        let r = layout_view_rect(&d, "L").unwrap_or(Bounds2::EMPTY);
        assert!((r.height() - 42.0).abs() < 1e-9, "{r:?}");
        assert!((r.width() - 42.0 * 297.0 / 210.0).abs() < 1e-9 && r.center().dist(Vec2::new(100.0, 50.0)) < 1e-9, "{r:?}");
        for hostile in [(Vec2::new(f64::NAN, 0.0), 10.0), (Vec2::ZERO, 0.0), (Vec2::ZERO, f64::INFINITY), (Vec2::ZERO, -3.0)] {
            set(&mut d, hostile);
            assert_eq!(layout_view_rect(&d, "L"), None, "{hostile:?}");
        }
    }

    /// A Layout plot area at 1:1 prints the sheet where it is (a sheet placed off the origin
    /// included); at another scale it is scaled from the printable corner; fitted, centred.
    #[test]
    fn a_layout_sheet_is_scaled_from_its_printable_corner() {
        let page = PageSetup { width_mm: 210.0, height_mm: 297.0, margins_mm: [5.0; 4], landscape: true, ..PageSetup::default() };
        let mut sheet = Sheet::from_page(&page, 1.0);
        sheet.origin = Vec2::new(-20.0, 30.0);
        sheet.printable = Bounds2 { min: sheet.printable.min + sheet.origin, max: sheet.printable.max + sheet.origin };
        let map = |p: Vec2, s: f64, fit: Option<&Bounds2>| {
            let (from, to) = place_sheet(&sheet, fit, [0.0; 2]);
            (p - from) * s + to
        };
        // 1:1: every point lands at its place on the sheet (its distance from the sheet's corner).
        for p in [Vec2::new(-20.0, 30.0), Vec2::new(100.0, 80.0), Vec2::new(277.0, 240.0)] {
            assert!(map(p, 1.0, None).dist(p - sheet.origin) < 1e-9, "{p:?}");
        }
        // 1:2: the printable corner stays, the rest comes half as far from it.
        assert!(map(sheet.printable.min, 0.5, None).dist(Vec2::new(5.0, 5.0)) < 1e-9);
        assert!(map(sheet.printable.min + Vec2::new(100.0, 40.0), 0.5, None).dist(Vec2::new(55.0, 25.0)) < 1e-9);
        // Fitted: the box's centre on the printable centre.
        let b = Bounds2::new(Vec2::new(0.0, 0.0), Vec2::new(40.0, 20.0));
        assert!(map(b.center(), 2.0, Some(&b)).dist(Vec2::new(148.5, 105.0)) < 1e-9);
    }

    /// A Layout plot area is never centred, but the plot offset moves its sheet, as AutoCAD's
    /// X and Y offsets do: at 1:1, 1:2 and fitted alike, in millimetres also on an inch sheet.
    /// Hostile offsets are ignored.
    #[test]
    fn the_plot_offset_moves_a_layout_sheet() {
        let page = PageSetup { width_mm: 210.0, height_mm: 297.0, margins_mm: [5.0; 4], landscape: true, ..PageSetup::default() };
        let sheet = Sheet::from_page(&page, 1.0);
        let map = |sheet: &Sheet, p: Vec2, s: f64, fit: Option<&Bounds2>, offset: [f64; 2]| {
            let (from, to) = place_sheet(sheet, fit, offset);
            (p - from) * s + to
        };
        let b = Bounds2::new(Vec2::new(0.0, 0.0), Vec2::new(40.0, 20.0));
        let p = Vec2::new(100.0, 40.0);
        for (s, fit) in [(1.0, None), (0.5, None), (2.0, Some(&b))] {
            let at = map(&sheet, p, s, fit, [0.0; 2]);
            assert!(map(&sheet, p, s, fit, [12.0, -3.0]).dist(at + Vec2::new(12.0, -3.0)) < 1e-9, "{s} {fit:?}");
            assert!(map(&sheet, p, s, fit, [f64::NAN, 1e300]).dist(at) < 1e-9, "{s} {fit:?}: hostile");
        }
        // An inch sheet: 25.4 mm is one paper unit.
        let inches = Sheet::from_page(&page, 25.4);
        let at = map(&inches, p, 1.0, None, [0.0; 2]);
        assert!(map(&inches, p, 1.0, None, [25.4, 50.8]).dist(at + Vec2::new(1.0, 2.0)) < 1e-9);
    }

    /// Centred, the box's centre goes to the printable area's centre; not centred, its corner
    /// goes to the printable corner moved by the offset (millimetres, also on an inch sheet).
    #[test]
    fn a_placed_box_is_centred_or_offset() {
        let page = PageSetup { width_mm: 210.0, height_mm: 297.0, margins_mm: [5.0; 4], landscape: true, ..PageSetup::default() };
        let sheet = Sheet::from_page(&page, 1.0);
        let b = Bounds2::new(Vec2::new(100.0, 100.0), Vec2::new(140.0, 120.0));
        assert_eq!(place(&b, &sheet, true, [30.0, 40.0]), (Vec2::new(120.0, 110.0), sheet.printable.center()));
        assert_eq!(place(&b, &sheet, false, [30.0, 40.0]), (b.min, Vec2::new(35.0, 45.0)));
        let inches = Sheet::from_page(&page, 25.4);
        let (_, to) = place(&b, &inches, false, [25.4, 0.0]);
        assert!((to.x - (inches.printable.min.x + 1.0)).abs() < 1e-12 && to.y == inches.printable.min.y);
        assert_eq!(place(&b, &sheet, false, [f64::NAN, f64::INFINITY]).1, sheet.printable.min, "hostile offsets are ignored");
    }
}
