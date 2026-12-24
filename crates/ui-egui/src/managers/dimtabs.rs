//! The tabs of the Dimension Style Manager, shared by the manager (which sends what changed
//! through `dimstyle`) and its New, Modify and Override dialogs (which keep a working copy until
//! OK). Each tab edits a style in place.

use draftcraft_doc::DimStyle;
use egui::vec2;
use serde_json::Value;

use super::{LWEIGHTS, arrow_choices, color_picker, expr_field, linetype_picker, lweight_name, num_field};

/// Tabs 0 to 6: Lines, Symbols & Arrows, Text, Fit, Primary Units, Alternate Units, Tolerances.
pub(super) const EDIT_TABS: usize = 7;

/// A length shown in the Primary Units tab's sample: 10 7/16, exact in sixteenths.
const SAMPLE: f64 = 10.4375;

/// The drawing's names a tab offers.
pub(super) struct Lists {
    pub linetypes: Vec<String>,
    pub text_styles: Vec<String>,
}

/// Draw tab `tab` (0 to 6) editing `st`. `salt` keeps the manager's fields apart from a
/// dialog's.
pub(super) fn tab(ui: &mut egui::Ui, tab: usize, st: &mut DimStyle, salt: &str, lists: &Lists) {
    let grid = egui::Grid::new((salt, "tab", tab)).num_columns(2).spacing(vec2(10.0, 6.0));
    grid.show(ui, |ui| match tab {
        0 => lines(ui, st, salt, lists),
        1 => arrows(ui, st, salt),
        2 => text(ui, st, salt, lists),
        3 => fit(ui, st, salt),
        4 => units(ui, st, salt),
        5 => alternate(ui, st, salt),
        _ => tolerances(ui, st, salt),
    });
}

/// The fields of `after` that differ from `before` (the name aside), for `dimstyle`.
pub(super) fn changes(before: &DimStyle, after: &DimStyle) -> serde_json::Map<String, Value> {
    let a = serde_json::to_value(before).unwrap_or(Value::Null);
    let b = serde_json::to_value(after).unwrap_or(Value::Null);
    let mut out = serde_json::Map::new();
    if let (Some(a), Some(b)) = (a.as_object(), b.as_object()) {
        for (k, v) in b {
            if k != "name" && a.get(k) != Some(v) {
                out.insert(k.clone(), v.clone());
            }
        }
    }
    out
}

/// A number row. Negative values are refused unless `negative_ok`.
fn num(ui: &mut egui::Ui, salt: &str, key: &str, label: &str, v: &mut f64, negative_ok: bool) {
    let id = ui.label(label).id;
    if let Some(n) = num_field(ui, (salt, key), *v, Some(id)).filter(|x| negative_ok || *x >= 0.0) {
        *v = n;
    }
    ui.end_row();
}

fn check(ui: &mut egui::Ui, label: &str, v: &mut bool) {
    ui.label("");
    ui.checkbox(v, label);
    ui.end_row();
}

/// A drop-down of `(label, value)` choices, the labels in the interface language.
fn choice<T: PartialEq + Copy>(ui: &mut egui::Ui, id: impl egui::AsIdSalt, label: &str, v: &mut T, options: &[(&str, T)]) {
    ui.label(label);
    let shown = options.iter().find(|(_, o)| o == v).or(options.first()).map_or("", |(l, _)| crate::i18n::t(l));
    craft_ui::ComboBox::from_id_salt(id).selected_text(shown).show_ui(ui, |ui| {
        for (l, o) in options {
            if ui.selectable_label(o == v, crate::i18n::t(l)).clicked() {
                *v = *o;
            }
        }
    });
    ui.end_row();
}

fn color(ui: &mut egui::Ui, label: &str, v: &mut draftcraft_color::Color) {
    if let Some(c) = color_picker(ui, label, v) {
        *v = c;
    }
    ui.end_row();
}

fn lineweight(ui: &mut egui::Ui, id: impl egui::AsIdSalt, label: &str, v: &mut i16) {
    ui.label(label);
    craft_ui::ComboBox::from_id_salt(id).selected_text(lweight_name(i64::from(*v))).show_ui(ui, |ui| {
        for code in LWEIGHTS {
            if ui.selectable_label(*code == i64::from(*v), crate::i18n::t(&lweight_name(*code))).clicked()
                && let Ok(c) = i16::try_from(*code)
            {
                *v = c;
            }
        }
    });
    ui.end_row();
}

/// An arrowhead drop-down; `same` offers "(same as DIMBLK)" as the empty value, otherwise the
/// empty value is closed filled.
fn arrow(ui: &mut egui::Ui, id: impl egui::AsIdSalt, label: &str, v: &mut String, same: bool) {
    ui.label(label);
    let empty = if same { "(same as DIMBLK)" } else { "closedfilled" };
    craft_ui::ComboBox::from_id_salt(id).selected_text(if v.is_empty() { empty } else { v.as_str() }).show_ui(ui, |ui| {
        if same && ui.selectable_label(v.is_empty(), empty).clicked() {
            v.clear();
        }
        for c in arrow_choices() {
            let on = if v.is_empty() { !same && c == "closedfilled" } else { c == v.as_str() };
            if ui.selectable_label(on, c).clicked() {
                *v = if c == "closedfilled" { String::new() } else { c.to_string() };
            }
        }
    });
    ui.end_row();
}

/// Which zero-suppression boxes a linear format reads: the decimal ones (leading, trailing) and
/// the feet and inch ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ZeroBoxes {
    decimal: bool,
    feet_inches: bool,
}

/// The zero-suppression boxes DIMLUNIT `unit` reads: decimal places in scientific, decimal and
/// engineering values, feet and inches in engineering and architectural ones; fractional values
/// have neither.
fn zero_boxes(unit: u8) -> ZeroBoxes {
    ZeroBoxes { decimal: matches!(unit, 1 | 2 | 3 | 6), feet_inches: matches!(unit, 3 | 4) }
}

/// The zero-suppression boxes DIMALTU `unit` reads (6 and 7 are architectural and fractional
/// without stacking, 8 decimal).
fn alt_zero_boxes(unit: u8) -> ZeroBoxes {
    zero_boxes(match unit {
        6 => 4,
        7 => 5,
        8 => 2,
        u => u,
    })
}

/// DIMZIN (or DIMALTZ) as the four boxes: hide leading zeros (4), hide trailing zeros (8), hide
/// zero feet, hide zero inches. Feet and inches are the low two bits, a list rather than two
/// flags: 0 hides both, 1 shows both, 2 shows zero feet only, 3 shows zero inches only.
fn zin_boxes(v: u8) -> [bool; 4] {
    let (feet, inches) = match v & 3 {
        0 => (true, true),
        1 => (false, false),
        2 => (false, true),
        _ => (true, false),
    };
    [v & 4 != 0, v & 8 != 0, feet, inches]
}

/// The DIMZIN value of the four boxes ([`zin_boxes`]), the bits above them kept from `v`.
fn zin_value(v: u8, [leading, trailing, feet, inches]: [bool; 4]) -> u8 {
    let low = match (feet, inches) {
        (true, true) => 0,
        (false, false) => 1,
        (false, true) => 2,
        (true, false) => 3,
    };
    (v & !0x0F) | low | if leading { 4 } else { 0 } | if trailing { 8 } else { 0 }
}

/// Zero suppression: leading and trailing zeros of decimal values, zero feet and zero inches;
/// only the boxes the format reads can be changed.
fn zeros(ui: &mut egui::Ui, label: &str, v: &mut u8, applies: ZeroBoxes) {
    ui.label(label);
    let mut boxes = zin_boxes(*v);
    ui.horizontal(|ui| {
        let enabled = [applies.decimal, applies.decimal, applies.feet_inches, applies.feet_inches];
        for ((b, l), on) in boxes.iter_mut().zip(["Leading", "Trailing", "Zero feet", "Zero inches"]).zip(enabled) {
            ui.add_enabled(on, egui::Checkbox::new(b, crate::i18n::t(l)));
        }
    });
    *v = zin_value(*v, boxes);
    ui.end_row();
}

fn lines(ui: &mut egui::Ui, st: &mut DimStyle, salt: &str, lists: &Lists) {
    num(ui, salt, "extOffset", "Extension line offset (DIMEXO)", &mut st.ext_offset, true);
    num(ui, salt, "extExtend", "Extension beyond dim line (DIMEXE)", &mut st.ext_extend, true);
    num(ui, salt, "dimLineExtend", "Dim line extension (DIMDLE)", &mut st.dim_line_extend, true);
    check(ui, "Suppress dimension line 1 (DIMSD1)", &mut st.suppress_dim1);
    check(ui, "Suppress dimension line 2 (DIMSD2)", &mut st.suppress_dim2);
    color(ui, "Dim line color (DIMCLRD)", &mut st.dim_line_color);
    color(ui, "Ext line color (DIMCLRE)", &mut st.ext_line_color);
    color(ui, "Text color (DIMCLRT)", &mut st.text_color);
    for (key, label, v) in [
        ("lt_dim", "Dim linetype (DIMLTYPE)", &mut st.dim_linetype),
        ("lt_ex1", "Ext linetype 1 (DIMLTEX1)", &mut st.ext_linetype1),
        ("lt_ex2", "Ext linetype 2 (DIMLTEX2)", &mut st.ext_linetype2),
    ] {
        if let Some(n) = linetype_picker(ui, (salt, key), label, v.as_str(), &lists.linetypes) {
            *v = n;
        }
        ui.end_row();
    }
    check(ui, "Suppress extension line 1 (DIMSE1)", &mut st.suppress_ext1);
    check(ui, "Suppress extension line 2 (DIMSE2)", &mut st.suppress_ext2);
    lineweight(ui, (salt, "dlw"), "Dim lineweight", &mut st.dim_lineweight);
    lineweight(ui, (salt, "elw"), "Ext lineweight", &mut st.ext_lineweight);
    num(ui, salt, "baselineSpacing", "Baseline spacing (DIMDLI)", &mut st.baseline_spacing, true);
}

fn arrows(ui: &mut egui::Ui, st: &mut DimStyle, salt: &str) {
    num(ui, salt, "arrowSize", "Arrow size (DIMASZ)", &mut st.arrow_size, true);
    num(ui, salt, "tickSize", "Tick size (DIMTSZ)", &mut st.tick_size, true);
    arrow(ui, (salt, "blk"), "Arrow (DIMBLK)", &mut st.arrow_block, false);
    arrow(ui, (salt, "ldr"), "Leader arrow (DIMLDRBLK)", &mut st.leader_arrow_block, false);
    arrow(ui, (salt, "blk1"), "First arrow (DIMBLK1)", &mut st.arrow_block1, true);
    arrow(ui, (salt, "blk2"), "Second arrow (DIMBLK2)", &mut st.arrow_block2, true);
}

fn text(ui: &mut egui::Ui, st: &mut DimStyle, salt: &str, lists: &Lists) {
    num(ui, salt, "textHeight", "Text height (DIMTXT)", &mut st.text_height, false);
    num(ui, salt, "textGap", "Text gap (DIMGAP)", &mut st.text_gap, true);
    choice(ui, (salt, "tf"), "Text background (DIMTFILL)", &mut st.text_fill, &[("None", 0), ("Background", 1), ("Color", 2)]);
    if st.text_fill == 2 {
        color(ui, "Text fill color (DIMTFILLCLR)", &mut st.text_fill_color);
    }
    ui.label("Text style (DIMTXSTY)");
    craft_ui::ComboBox::from_id_salt((salt, "txsty")).selected_text(st.text_style.as_str()).show_ui(ui, |ui| {
        for s in &lists.text_styles {
            if ui.selectable_label(*s == st.text_style, s).clicked() {
                st.text_style.clone_from(s);
            }
        }
    });
    ui.end_row();
    choice(ui, (salt, "tad"), "Text vertical placement (DIMTAD)", &mut st.text_above, TEXT_PLACEMENTS);
}

/// DIMTAD's values: centred on the dimension line, above it, on the side away from the
/// definition points, JIS (drawn as above), below it.
const TEXT_PLACEMENTS: &[(&str, u8)] = &[("Centered", 0), ("Above", 1), ("Outside", 2), ("JIS", 3), ("Below", 4)];

fn fit(ui: &mut egui::Ui, st: &mut DimStyle, salt: &str) {
    num(ui, salt, "scale", "Overall scale (DIMSCALE)", &mut st.scale, true);
    check(ui, "Annotative", &mut st.annotative);
    choice(ui, (salt, "fit"), "Fit strategy (DIMATFIT)", &mut st.fit, &[("Both", 0), ("Arrows", 1), ("Text", 2), ("Best", 3)]);
    check(ui, "Text always inside (DIMTIX)", &mut st.text_inside);
    check(ui, "Suppress outside arrows (DIMSOXD)", &mut st.suppress_outside_arrows);
}

/// Architectural and fractional units read DIMDEC as a denominator (1/2^n).
fn fractional(unit: u8) -> bool {
    matches!(unit, 4 | 5)
}

/// How precision `n` shows in a format: `0.00`, `1/16`, `0.00E+01`.
pub(super) fn precision_label(unit: u8, n: u8) -> String {
    let n = n.min(8);
    if fractional(unit) {
        return if n == 0 { "1".into() } else { format!("1/{}", 1_u32 << n) };
    }
    let digits = if n == 0 { "0".to_string() } else { format!("0.{}", "0".repeat(usize::from(n))) };
    if unit == 1 { format!("{digits}E+01") } else { digits }
}

/// The unit marks offered for DIMPOST in linear format `unit`: (label, the text after the
/// measurement). Engineering and architectural values end in their inch or foot mark already.
fn unit_suffixes(unit: u8) -> Vec<(String, &'static str)> {
    let marks = [
        (crate::i18n::t("None").to_string(), ""),
        (format!("{} (\")", crate::i18n::t("Inches")), "\""),
        (format!("{} (')", crate::i18n::t("Feet")), "'"),
        (format!("{} (mm)", crate::i18n::t("Millimeters")), " mm"),
        (format!("{} (cm)", crate::i18n::t("Centimeters")), " cm"),
        (format!("{} (m)", crate::i18n::t("Meters")), " m"),
    ];
    marks.into_iter().filter(|(_, m)| draftcraft_render::unit_post(m, unit) == *m).collect()
}

/// The note under a DIMPOST that only adds the inch or foot mark these units end in already.
const MARK_NOT_SHOWN: &str = "Not shown: these units end in their own inch or foot mark.";

/// The unit mark a DIMPOST template adds after the measurement, if that is all it does.
pub(super) fn suffix_of(post: &str) -> Option<&str> {
    match post.split_once("<>") {
        Some(("", after)) if !after.contains("<>") => Some(after),
        Some(_) => None,
        None => Some(post),
    }
}

/// DIMPOST applied to a measurement as the dimension shows it.
pub(super) fn with_post(post: &str, value: &str) -> String {
    if post.contains("<>") { post.replacen("<>", value, 1) } else { format!("{value}{post}") }
}

fn units(ui: &mut egui::Ui, st: &mut DimStyle, salt: &str) {
    choice(
        ui,
        (salt, "lunit"),
        "Unit format (DIMLUNIT)",
        &mut st.linear_unit,
        &[("Scientific", 1), ("Decimal", 2), ("Engineering", 3), ("Architectural", 4), ("Fractional", 5), ("Windows", 6)],
    );
    // The precision reads in the format chosen: 0.0000 or 1/16.
    let unit = st.linear_unit;
    ui.label(format!("{} (DIMDEC)", crate::i18n::t("Precision")));
    craft_ui::ComboBox::from_id_salt((salt, "dec")).selected_text(precision_label(unit, st.decimals)).show_ui(ui, |ui| {
        for n in 0..=8_u8 {
            if ui.selectable_label(st.decimals == n, precision_label(unit, n)).clicked() {
                st.decimals = n;
            }
        }
    });
    ui.end_row();
    if fractional(unit) {
        choice(ui, (salt, "frac"), "Fraction format (DIMFRAC)", &mut st.fraction_format, &[("Horizontal", 0), ("Diagonal", 1), ("Not stacked", 2)]);
        // The size of stacked fractions, shared with tolerances (Tolerances tab).
        let label = format!("{} (DIMTFAC)", crate::i18n::t("Fraction height scale"));
        num(ui, salt, "fracScale", &label, &mut st.tol_scale, false);
    }
    // The unit mark: the measurement with ", ', mm... after it, or a DIMPOST of its own.
    // An inch mark left from a fractional format shows as what the dimension shows: none.
    let marks = unit_suffixes(unit);
    let mine = suffix_of(draftcraft_render::unit_post(&st.post, unit)).and_then(|s| marks.iter().find(|(_, m)| *m == s));
    ui.label(format!("{} (DIMPOST)", crate::i18n::t("Unit suffix")));
    let custom = crate::i18n::t("Custom");
    craft_ui::ComboBox::from_id_salt((salt, "mark")).selected_text(mine.map_or(custom, |(l, _)| l.as_str())).show_ui(ui, |ui| {
        for (l, m) in &marks {
            if ui.selectable_label(mine.is_some_and(|(_, x)| x == m), l).clicked() {
                st.post = if m.is_empty() { String::new() } else { format!("<>{m}") };
            }
        }
    });
    ui.end_row();
    ui.label("Prefix/suffix (DIMPOST)");
    if let Some(t) = expr_field(ui, ui.make_persistent_id((salt, "post", &st.name)), &st.post, None) {
        st.post = t;
    }
    ui.end_row();
    if draftcraft_render::unit_post(&st.post, unit) != st.post {
        // A mark left from another format: say why the dimension doesn't show it.
        ui.label("");
        ui.label(egui::RichText::new(crate::i18n::t(MARK_NOT_SHOWN)).weak());
        ui.end_row();
    }
    num(ui, salt, "round", "Rounding (DIMRND)", &mut st.round, true);
    num(ui, salt, "linearFactor", "Scale factor (DIMLFAC)", &mut st.linear_factor, true);
    zeros(ui, "Zero suppression (DIMZIN)", &mut st.zero_suppression, zero_boxes(unit));
    ui.label("Decimal separator (DIMDSEP)");
    if let Some(t) = expr_field(ui, ui.make_persistent_id((salt, "dsep", &st.name)), &st.decimal_separator, None) {
        st.decimal_separator = t;
    }
    ui.end_row();
    ui.label(crate::i18n::t("Sample"));
    let sample = with_post(draftcraft_render::unit_post(&st.post, unit), &draftcraft_render::format_linear_value(SAMPLE, st));
    ui.label(egui::RichText::new(sample).monospace().strong());
    ui.end_row();
}

fn alternate(ui: &mut egui::Ui, st: &mut DimStyle, salt: &str) {
    check(ui, "Enable alternate units (DIMALT)", &mut st.alt);
    num(ui, salt, "altFactor", "Multiplier (DIMALTF)", &mut st.alt_factor, true);
    num(ui, salt, "altRound", "Rounding (DIMALTRND)", &mut st.alt_round, true);
    choice(
        ui,
        (salt, "altu"),
        "Unit (DIMALTU)",
        &mut st.alt_unit,
        &[
            ("Scientific", 1),
            ("Decimal", 2),
            ("Engineering", 3),
            ("Architectural (stacked)", 4),
            ("Fractional (stacked)", 5),
            ("Architectural", 6),
            ("Fractional", 7),
            ("Windows", 8),
        ],
    );
    zeros(ui, "Alt zero suppression (DIMALTZ)", &mut st.alt_zero_suppression, alt_zero_boxes(st.alt_unit));
}

fn tolerances(ui: &mut egui::Ui, st: &mut DimStyle, salt: &str) {
    check(ui, "Show tolerances (DIMTOL/DIMLIM)", &mut st.tolerance);
    num(ui, salt, "tolPlus", "Upper value (DIMTP)", &mut st.tol_plus, true);
    num(ui, salt, "tolMinus", "Lower value (DIMTM)", &mut st.tol_minus, true);
    num(ui, salt, "tolScale", "Text scale (DIMTFAC)", &mut st.tol_scale, true);
    choice(ui, (salt, "tolj"), "Justification (DIMTOLJ)", &mut st.tol_just, &[("Align bottom", 0), ("Align middle", 1), ("Align top", 2)]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn precision_reads_as_the_format_shows_it() {
        assert_eq!(precision_label(2, 0), "0");
        assert_eq!(precision_label(2, 3), "0.000");
        assert_eq!(precision_label(5, 4), "1/16");
        assert_eq!(precision_label(4, 0), "1");
        assert_eq!(precision_label(1, 2), "0.00E+01");
        assert_eq!(precision_label(5, 200), "1/256");
    }

    #[test]
    fn unit_marks_are_read_from_dimpost() {
        assert_eq!(suffix_of("<>\""), Some("\""));
        assert_eq!(suffix_of("\""), Some("\""));
        assert_eq!(suffix_of(""), Some(""));
        assert_eq!(suffix_of("<> mm"), Some(" mm"));
        assert_eq!(suffix_of("R<>"), None);
        assert_eq!(with_post("<>\"", "10 7/16"), "10 7/16\"");
        assert_eq!(with_post(" mm", "12"), "12 mm");
        assert_eq!(with_post("R<> typ.", "5"), "R5 typ.");
    }

    #[test]
    fn changes_list_only_what_differs() {
        let a = DimStyle::default();
        let mut b = a.clone();
        assert!(changes(&a, &b).is_empty());
        b.linear_unit = 5;
        b.post = "<>\"".into();
        b.name = "Other".into();
        let c = changes(&a, &b);
        assert_eq!(c.len(), 2, "{c:?}");
        assert_eq!(c.get("linearUnit"), Some(&serde_json::json!(5)));
    }

    #[test]
    fn zero_suppression_boxes_read_and_write_dimzin() {
        // [hide leading, hide trailing, hide zero feet, hide zero inches]
        for (v, boxes) in [
            (0, [false, false, true, true]),
            (1, [false, false, false, false]),
            (2, [false, false, false, true]),
            (3, [false, false, true, false]),
            (4, [true, false, true, true]),
            (8, [false, true, true, true]),
            (12, [true, true, true, true]),
            (13, [true, true, false, false]),
        ] {
            assert_eq!(zin_boxes(v), boxes, "DIMZIN {v}");
            assert_eq!(zin_value(v, boxes), v, "DIMZIN {v} back");
        }
        // Ticking a box changes its own bit only.
        assert_eq!(zin_value(0, [true, false, true, true]), 4, "hide leading zeros");
        assert_eq!(zin_value(0, [false, true, true, true]), 8, "hide trailing zeros");
        assert_eq!(zin_value(1, [false, false, true, false]), 3, "hide zero feet");
        assert_eq!(zin_value(1, [false, false, false, true]), 2, "hide zero inches");
        // Bits the boxes don't show are kept.
        assert_eq!(zin_value(0x13, zin_boxes(0x13)), 0x13);
    }

    #[test]
    fn only_the_zero_boxes_a_format_reads_are_enabled() {
        let on = |unit| {
            let b = zero_boxes(unit);
            (b.decimal, b.feet_inches)
        };
        assert_eq!(
            [on(1), on(2), on(3), on(4), on(5), on(6)],
            [(true, false), (true, false), (true, true), (false, true), (false, false), (true, false)]
        );
        let alt = |unit| {
            let b = alt_zero_boxes(unit);
            (b.decimal, b.feet_inches)
        };
        assert_eq!([alt(3), alt(4), alt(6), alt(7), alt(8)], [(true, true), (false, true), (false, true), (false, false), (true, false)]);
    }

    #[test]
    fn text_placement_lists_every_dimtad_value() {
        assert_eq!(TEXT_PLACEMENTS.iter().map(|(_, v)| *v).collect::<Vec<_>>(), [0, 1, 2, 3, 4]);
        assert_eq!(TEXT_PLACEMENTS.iter().find(|(_, v)| *v == 3).map(|(l, _)| *l), Some("JIS"));
        assert_eq!(TEXT_PLACEMENTS.iter().find(|(_, v)| *v == 4).map(|(l, _)| *l), Some("Below"));
    }

    #[test]
    fn architectural_and_engineering_offer_no_inch_or_foot_suffix() {
        let marks = |unit| unit_suffixes(unit).into_iter().map(|(_, m)| m).collect::<Vec<_>>();
        for unit in [3, 4] {
            assert_eq!(marks(unit), ["", " mm", " cm", " m"], "DIMLUNIT {unit}");
        }
        for unit in [1, 2, 5, 6] {
            assert_eq!(marks(unit), ["", "\"", "'", " mm", " cm", " m"], "DIMLUNIT {unit}");
        }
    }
}
