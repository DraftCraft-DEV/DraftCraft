//! The tabs of the Dimension Style Manager, shared by the manager (which sends what changed
//! through `dimstyle`) and its New, Modify and Override dialogs (which keep a working copy until
//! OK). Each tab edits a style in place.

use draftcraft_doc::DimStyle;
use egui::vec2;
use serde_json::Value;

use super::{LWEIGHTS, arrow_choices, color_picker, expr_field, linetype_picker, lweight_name, num_field};

/// Units presets, "Show units", angular units, the tolerance method and the other choices.
mod format;
pub(crate) use format::OPEN_TEXT_STYLE;

/// Tabs 0 to 6: Lines, Symbols & Arrows, Text, Fit, Primary Units, Alternate Units, Tolerances.
pub(super) const EDIT_TABS: usize = 7;

/// A length shown in the Primary Units tab's sample: 10 7/16, exact in sixteenths.
const SAMPLE: f64 = 10.4375;

/// The drawing's names a tab offers.
pub(super) struct Lists {
    pub linetypes: Vec<String>,
    pub text_styles: Vec<String>,
    /// The text styles with a fixed height (which draws dimension text instead of DIMTXT).
    pub fixed_heights: Vec<(String, f64)>,
    /// The drawing's length unit, which units presets convert from.
    pub drawing: draftcraft_doc::dimunits::LengthUnit,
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
        4 => units(ui, st, salt, lists),
        5 => alternate(ui, st, salt, lists),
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

/// A drop-down of `(label, value)` choices.
fn choice<T: PartialEq + Copy>(ui: &mut egui::Ui, id: impl egui::AsIdSalt, label: &str, v: &mut T, options: &[(&str, T)]) {
    ui.label(label);
    let shown = options.iter().find(|(_, o)| o == v).or(options.first()).map_or("", |(l, _)| *l);
    craft_ui::ComboBox::from_id_salt(id).selected_text(shown).show_ui(ui, |ui| {
        for (l, o) in options {
            if ui.selectable_label(o == v, *l).clicked() {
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

/// DIMZIN-style bits: leading, trailing, zero feet, zero inches.
fn zeros(ui: &mut egui::Ui, label: &str, v: &mut u8) {
    ui.label(label);
    let mut bits = [*v & 1 != 0, *v & 2 != 0, *v & 4 != 0, *v & 8 != 0];
    ui.horizontal(|ui| {
        for (b, l) in bits.iter_mut().zip(["Leading", "Trailing", "Zero feet", "Zero inches"]) {
            ui.checkbox(b, l);
        }
    });
    let new = bits.iter().enumerate().fold(0_u8, |acc, (i, b)| if *b { acc | (1 << i) } else { acc });
    *v = (*v & !0x0F) | new;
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
    format::text_style(ui, st, salt, lists);
    choice(ui, (salt, "tad"), "Text vertical placement (DIMTAD)", &mut st.text_above, &[("Centered", 0), ("Above", 1), ("Outside", 2), ("JIS", 4)]);
    format::text_placement(ui, st, salt);
}

fn fit(ui: &mut egui::Ui, st: &mut DimStyle, salt: &str) {
    num(ui, salt, "scale", "Overall scale (DIMSCALE)", &mut st.scale, true);
    check(ui, "Annotative", &mut st.annotative);
    choice(ui, (salt, "fit"), "Fit strategy (DIMATFIT)", &mut st.fit, &[("Both", 0), ("Arrows", 1), ("Text", 2), ("Best", 3)]);
    check(ui, "Text always inside (DIMTIX)", &mut st.text_inside);
    check(ui, "Suppress outside arrows (DIMSOXD)", &mut st.suppress_outside_arrows);
    format::fit(ui, st, salt);
}

/// Architectural and fractional units read DIMDEC as a denominator (1/2^n).
fn fractional(unit: u8) -> bool {
    matches!(unit, 4 | 5)
}

/// DIMPOST applied to a measurement as the dimension shows it.
pub(super) fn with_post(post: &str, value: &str) -> String {
    if post.contains("<>") { post.replacen("<>", value, 1) } else { format!("{value}{post}") }
}

fn units(ui: &mut egui::Ui, st: &mut DimStyle, salt: &str, lists: &Lists) {
    format::preset(ui, st, salt, lists.drawing, false);
    let before = st.linear_unit;
    choice(
        ui,
        (salt, "lunit"),
        "Unit format (DIMLUNIT)",
        &mut st.linear_unit,
        &[("Scientific", 1), ("Decimal", 2), ("Engineering", 3), ("Architectural", 4), ("Fractional", 5), ("Windows", 6)],
    );
    // Architectural and Engineering print their own foot and inch marks: never a second one.
    if st.linear_unit != before {
        st.post = draftcraft_doc::dimunits::without_doubled_marks(st.linear_unit, &st.post);
    }
    // The precision reads in the format chosen: 0.0000 or 0'-0 1/16".
    let unit = st.linear_unit;
    format::linear_precision(ui, (salt, "dec"), &format!("{} (DIMDEC)", crate::i18n::t("Precision")), &mut st.decimals, unit);
    if fractional(unit) {
        choice(ui, (salt, "frac"), "Fraction format (DIMFRAC)", &mut st.fraction_format, &[("Horizontal", 0), ("Diagonal", 1), ("Not stacked", 2)]);
        format::fraction_height(ui, st, salt);
    }
    // The unit mark: the measurement with ", in, mm... after it.
    format::primary_show_units(ui, st, salt, lists.drawing);
    ui.label("Prefix/suffix (DIMPOST)");
    if let Some(t) = expr_field(ui, ui.make_persistent_id((salt, "post", &st.name)), &st.post, None) {
        st.post = t;
    }
    ui.end_row();
    num(ui, salt, "round", "Rounding (DIMRND)", &mut st.round, true);
    num(ui, salt, "linearFactor", "Scale factor (DIMLFAC)", &mut st.linear_factor, true);
    zeros(ui, "Zero suppression (DIMZIN)", &mut st.zero_suppression);
    ui.label("Decimal separator (DIMDSEP)");
    if let Some(t) = expr_field(ui, ui.make_persistent_id((salt, "dsep", &st.name)), &st.decimal_separator, None) {
        st.decimal_separator = t;
    }
    ui.end_row();
    ui.label(crate::i18n::t("Sample"));
    let sample = with_post(&st.post, &draftcraft_render::format_linear_value(SAMPLE, st));
    ui.label(egui::RichText::new(sample).monospace().strong());
    ui.end_row();
    format::angular(ui, st, salt);
}

fn alternate(ui: &mut egui::Ui, st: &mut DimStyle, salt: &str, lists: &Lists) {
    check(ui, "Enable alternate units (DIMALT)", &mut st.alt);
    format::preset(ui, st, salt, lists.drawing, true);
    num(ui, salt, "altFactor", "Multiplier (DIMALTF)", &mut st.alt_factor, true);
    num(ui, salt, "altRound", "Rounding (DIMALTRND)", &mut st.alt_round, true);
    let before = st.alt_unit;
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
    if st.alt_unit != before {
        st.alt_post = draftcraft_doc::dimunits::without_doubled_marks(draftcraft_doc::dimunits::linear_format_of_alt(st.alt_unit), &st.alt_post);
    }
    format::alternate(ui, st, salt, lists.drawing);
    zeros(ui, "Alt zero suppression (DIMALTZ)", &mut st.alt_zero_suppression);
}

fn tolerances(ui: &mut egui::Ui, st: &mut DimStyle, salt: &str) {
    format::tolerances(ui, st, salt);
    if matches!(st.tolerance_method(), draftcraft_doc::dimunits::ToleranceMethod::None | draftcraft_doc::dimunits::ToleranceMethod::Basic) {
        return;
    }
    num(ui, salt, "tolScale", "Text scale (DIMTFAC)", &mut st.tol_scale, true);
    choice(ui, (salt, "tolj"), "Justification (DIMTOLJ)", &mut st.tol_just, &[("Bottom", 0), ("Middle", 1), ("Top", 2)]);
    zeros(ui, "Tolerance zero suppression (DIMTZIN)", &mut st.tol_zero_suppression);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dimpost_places_the_measurement() {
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
}
