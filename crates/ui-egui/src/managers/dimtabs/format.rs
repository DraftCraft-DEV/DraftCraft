//! The units and text choices of the dimension style tabs: a units preset, "Show units",
//! precision lists that read in the chosen format, angular units, the tolerance method, text
//! alignment and position, and the settings a style stores and draws that had no control
//! (DIMJUST, DIMTMOVE, DIMTOFL, DIMTFAC for fractions, DIMALTD, DIMAPOST). Every choice writes
//! standard DIMSTYLE variables (`draftcraft_doc::dimunits`), so other programs read the style
//! the same.

use draftcraft_doc::DimStyle;
use draftcraft_doc::dimunits::{self as du, DrawingUnit, LengthUnit, TextAlignment, ToleranceMethod, UnitsPreset};

use super::{check, choice, num};

/// A length the presets' samples show, in inches: 2'-10 7/16", exact in sixteenths.
const SAMPLE_INCHES: f64 = 34.4375;

/// egui memory flag: the Text tab's "..." button asks for the Text Style dialog.
pub(crate) const OPEN_TEXT_STYLE: &str = "dimstyle_open_text_style";

/// A drop-down row: `label`, then a combo box showing `shown` whose list `add` draws.
fn combo(ui: &mut egui::Ui, id: impl egui::AsIdSalt, label: &str, shown: &str, add: impl FnOnce(&mut egui::Ui)) {
    let caption = ui.label(label);
    craft_ui::ComboBox::from_id_salt(id).selected_text(shown).show_ui(ui, add).response.labelled_by(caption.id);
    ui.end_row();
}

/// A small note under a row, in the second column.
fn note(ui: &mut egui::Ui, text: &str) {
    ui.label("");
    ui.label(egui::RichText::new(text).small().color(crate::theme::Tokens::get().text_dim));
    ui.end_row();
}

/// What a preset shows for the sample length in a drawing in `drawing` units, as the real
/// formatter writes it: `2'-10 7/16"`, `874.7 mm`. A preset that names the unit it converts
/// from (Architectural, from a millimeter drawing) measures the sample in that unit.
fn preset_sample(p: &UnitsPreset, st: &DimStyle, drawing: DrawingUnit, alt: bool) -> String {
    let mut s = st.clone();
    let measured = SAMPLE_INCHES * LengthUnit::Inch.factor_to(p.from.unwrap_or(drawing.unit));
    if alt {
        p.apply_alt(&mut s, drawing);
        let fmt = DimStyle {
            linear_unit: du::linear_format_of_alt(s.alt_unit),
            decimals: s.alt_decimals,
            zero_suppression: s.alt_zero_suppression,
            round: s.alt_round,
            linear_factor: 1.0,
            fraction_format: 2,
            ..s.clone()
        };
        let v = measured * s.linear_factor * s.alt_factor;
        super::with_post(&s.alt_post, &draftcraft_render::format_linear_value(v, &fmt))
    } else {
        p.apply(&mut s, drawing);
        // The sample reads a fraction inline: a list can't stack one.
        s.fraction_format = 2;
        super::with_post(&s.post, &draftcraft_render::format_linear_value(measured, &s))
    }
}

/// "Units preset": one pick sets the format, precision, zero suppression, unit mark and scale
/// factor (`alt`: of the alternate units, which it turns on). "Custom" while the style matches
/// none.
pub(super) fn preset(ui: &mut egui::Ui, st: &mut DimStyle, salt: &str, drawing: DrawingUnit, alt: bool) {
    let (presets, current) =
        if alt { (du::ALT_PRESETS, du::matching_alt_preset(st, drawing)) } else { (du::PRESETS, du::matching_preset(st, drawing)) };
    let label = |p: &UnitsPreset| format!("{}  {}", crate::i18n::t(p.name), preset_sample(p, st, drawing, alt));
    let shown = current.map_or_else(|| crate::tl!("Custom").to_string(), label);
    let mut picked = None;
    combo(ui, (salt, "preset", alt), crate::tl!("Units preset"), &shown, |ui| {
        for p in presets {
            let mut entry = ui.selectable_label(current.is_some_and(|c| c.id == p.id), label(p));
            // A primary preset that converts says so before it is picked.
            let from = p.from.or(drawing.known.then_some(drawing.unit));
            if let Some(text) = from.filter(|_| !alt).and_then(|from| conversion(from, p.reads, p.linear_factor(drawing))) {
                entry = entry.on_hover_text(text);
            }
            if entry.clicked() {
                picked = Some(p);
            }
        }
    });
    match picked {
        Some(p) if alt => p.apply_alt(st, drawing),
        Some(p) => p.apply(st, drawing),
        None => {}
    }
    if alt {
        return;
    }
    // Say what the scale factor does: a preset never changes it unseen.
    if !drawing.known {
        note(ui, crate::tl!("No drawing units set (INSUNITS 0): presets do not convert lengths."));
    } else if let Some(text) = du::scaled_unit(st, drawing).and_then(|to| conversion(drawing.unit, to, st.linear_factor)) {
        ui.label("");
        ui.label(egui::RichText::new(text).small().color(crate::theme::Tokens::get().warn));
        ui.end_row();
    }
}

/// The note for a scale factor (DIMLFAC) that turns drawing unit `from` into `to`: "Converts
/// drawing Inches to Millimeters (DIMLFAC × 25.4)." None when it converts nothing.
fn conversion(from: LengthUnit, to: LengthUnit, factor: f64) -> Option<String> {
    if from == to || !factor.is_finite() || factor <= 0.0 || (factor - 1.0).abs() < 1e-9 {
        return None;
    }
    let factor = if factor < 1.0 { format!("1/{}", super::super::fmt_num(1.0 / factor)) } else { super::super::fmt_num(factor) };
    Some(crate::tf!(
        "Converts drawing {from} to {to} (DIMLFAC × {factor}).",
        from = crate::i18n::t(from.name()),
        to = crate::i18n::t(to.name()),
        factor = factor
    ))
}

/// The unit marks "Show units" offers: (label, the mark after the measurement).
fn marks() -> Vec<(String, &'static str)> {
    [("Inches", "\""), ("Inches", " in"), ("Feet", "'"), ("Feet", " ft"), ("Millimeters", " mm"), ("Centimeters", " cm"), ("Meters", " m")]
        .into_iter()
        .map(|(unit, mark)| (format!("{} ({})", crate::i18n::t(unit), mark.trim()), mark))
        .collect()
}

/// "Show units": the unit name or mark after the measurement, in the DIMPOST template `post`
/// (DIMAPOST for alternate units); the prefix and any other text stay. Architectural and
/// Engineering (`format`, a DIMLUNIT value) print their own foot and inch marks, so the row is
/// off for them. `measured_in` is the unit the numbers read in, when the scale factor says so:
/// a mark that names another unit gets a note and a button that converts.
pub(super) fn show_units(
    ui: &mut egui::Ui,
    id: impl egui::AsIdSalt,
    post: &mut String,
    format: u8,
    measured_in: Option<LengthUnit>,
) -> Option<LengthUnit> {
    let own_marks = du::format_marks_units(format);
    let marks = marks();
    let current = du::unit_mark(post);
    let shown = match current {
        _ if own_marks => crate::tl!("Feet and inch marks").to_string(),
        None => crate::tl!("Off").to_string(),
        Some(m) => marks.iter().find(|(_, x)| *x == m).map_or_else(|| m.trim().to_string(), |(l, _)| l.clone()),
    };
    let caption = ui.label(crate::tl!("Show units"));
    let mut picked = None;
    ui.add_enabled_ui(!own_marks, |ui| {
        craft_ui::ComboBox::from_id_salt(id)
            .selected_text(shown)
            .show_ui(ui, |ui| {
                if ui.selectable_label(current.is_none(), crate::tl!("Off")).clicked() {
                    picked = Some("");
                }
                for (l, m) in &marks {
                    if ui.selectable_label(current == Some(*m), l).clicked() {
                        picked = Some(*m);
                    }
                }
            })
            .response
            .labelled_by(caption.id)
            .on_hover_text(crate::tl!("Adds the unit name or mark after the measurement (DIMPOST)"))
            .on_disabled_hover_text(crate::tl!("Architectural and Engineering show feet and inch marks themselves"));
    });
    ui.end_row();
    if let Some(m) = picked {
        *post = du::with_unit_mark(post, m);
    }
    if own_marks {
        return None;
    }
    // A mark that names a unit the numbers are not in: say so, and offer to convert.
    let named = du::unit_of_mark(post)?;
    let have = measured_in.filter(|u| *u != named)?;
    let mut convert = false;
    ui.label("");
    ui.horizontal_wrapped(|ui| {
        let text =
            crate::tf!("The measurements read in {have}, not {named}.", have = crate::i18n::t(have.name()), named = crate::i18n::t(named.name()));
        ui.label(egui::RichText::new(text).small().color(crate::theme::Tokens::get().warn));
        convert = ui.small_button(crate::tf!("Convert to {unit}", unit = crate::i18n::t(named.name()))).clicked();
    });
    ui.end_row();
    convert.then_some(named)
}

/// A precision drop-down whose entries read in `format` (a DIMLUNIT value): `0'-0 1/16"`.
pub(super) fn linear_precision(ui: &mut egui::Ui, id: impl egui::AsIdSalt, label: &str, v: &mut u8, format: u8) {
    let mut picked = None;
    combo(ui, id, label, &du::linear_precision_label(format, *v), |ui| {
        for n in 0..=8_u8 {
            if ui.selectable_label(*v == n, du::linear_precision_label(format, n)).clicked() {
                picked = Some(n);
            }
        }
    });
    if let Some(n) = picked {
        *v = n;
    }
}

/// Primary Units: the preset, then (after the existing format rows) "Show units" with its
/// conversion, and DIMTFAC for stacked fractions.
pub(super) fn primary_show_units(ui: &mut egui::Ui, st: &mut DimStyle, salt: &str, drawing: DrawingUnit) {
    let measured_in = du::scaled_unit(st, drawing);
    if let Some(u) = show_units(ui, (salt, "show_units"), &mut st.post, st.linear_unit, measured_in) {
        st.linear_factor = drawing.unit.factor_to(u);
    }
}

/// DIMTFAC, the height of stacked fractions next to the text: Architectural and Fractional only.
pub(super) fn fraction_height(ui: &mut egui::Ui, st: &mut DimStyle, salt: &str) {
    if matches!(st.linear_unit, 4 | 5) && st.fraction_format != 2 {
        let label = format!("{} (DIMTFAC)", crate::i18n::t("Fraction height scale"));
        num(ui, salt, "fractionScale", &label, &mut st.tol_scale, false);
    }
}

/// Angular dimensions: format (DIMAUNIT), precision (DIMADEC) and zero suppression (DIMAZIN).
pub(super) fn angular(ui: &mut egui::Ui, st: &mut DimStyle, salt: &str) {
    ui.label(egui::RichText::new(crate::tl!("Angular dimensions")).strong());
    ui.end_row();
    let formats = [("Decimal degrees", 0_u8), ("Degrees, minutes, seconds", 1), ("Gradians", 2), ("Radians", 3)];
    choice(ui, (salt, "aunit"), crate::tl!("Units format (DIMAUNIT)"), &mut st.angular_unit, &formats);
    let unit = st.angular_unit;
    let mut picked = None;
    combo(ui, (salt, "adec"), crate::tl!("Precision (DIMADEC)"), &du::angular_precision_label(unit, st.angular_decimals), |ui| {
        for n in du::angular_precisions(unit) {
            if ui.selectable_label(st.angular_decimals == *n, du::angular_precision_label(unit, *n)).clicked() {
                picked = Some(*n);
            }
        }
    });
    if let Some(n) = picked {
        st.angular_decimals = n;
    }
    // DIMAZIN is not DIMZIN: 1 leading, 2 trailing.
    ui.label(crate::tl!("Zero suppression (DIMAZIN)"));
    ui.horizontal(|ui| {
        let (mut lead, mut trail) = (st.angular_zero_suppression & 1 != 0, st.angular_zero_suppression & 2 != 0);
        let a = ui.checkbox(&mut lead, crate::tl!("Leading")).changed();
        let b = ui.checkbox(&mut trail, crate::tl!("Trailing")).changed();
        if a || b {
            st.angular_zero_suppression = (st.angular_zero_suppression & !3) | u8::from(lead) | (u8::from(trail) << 1);
        }
    });
    ui.end_row();
}

/// Alternate Units: precision (DIMALTD) read in the alternate format, "Show units" and the
/// prefix and suffix (DIMAPOST).
pub(super) fn alternate(ui: &mut egui::Ui, st: &mut DimStyle, salt: &str, drawing: DrawingUnit) {
    let format = du::linear_format_of_alt(st.alt_unit);
    linear_precision(ui, (salt, "altd"), crate::tl!("Precision (DIMALTD)"), &mut st.alt_decimals, format);
    let measured_in = du::alt_scaled_unit(st, drawing);
    if let Some(u) = show_units(ui, (salt, "alt_show_units"), &mut st.alt_post, format, measured_in) {
        st.alt_factor = du::reads_in(st, drawing).factor_to(u);
    }
    let caption = ui.label(crate::tl!("Prefix/suffix (DIMAPOST)"));
    if let Some(t) = crate::parametric::expr_field(ui, ui.make_persistent_id((salt, "apost", &st.name)), &st.alt_post, Some(caption.id)) {
        st.alt_post = t;
    }
    ui.end_row();
}

/// Text tab: the "..." button beside the text style, and a note when that style's fixed height
/// draws the text instead of DIMTXT.
pub(super) fn text_style(ui: &mut egui::Ui, st: &mut DimStyle, salt: &str, lists: &super::Lists) {
    let caption = ui.label(crate::tl!("Text style (DIMTXSTY)"));
    ui.horizontal(|ui| {
        craft_ui::ComboBox::from_id_salt((salt, "txsty"))
            .selected_text(st.text_style.as_str())
            .show_ui(ui, |ui| {
                for s in &lists.text_styles {
                    if ui.selectable_label(*s == st.text_style, s).clicked() {
                        st.text_style.clone_from(s);
                    }
                }
            })
            .response
            .labelled_by(caption.id);
        if ui.button("...").on_hover_text(crate::tl!("Text Style: fonts and new styles")).clicked() {
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique(OPEN_TEXT_STYLE), true));
        }
    });
    ui.end_row();
    if let Some((_, h)) = lists.fixed_heights.iter().find(|(n, _)| n.eq_ignore_ascii_case(&st.text_style)) {
        note(
            ui,
            &crate::tf!("This text style has a fixed height of {height}, used instead of the text height above.", height = super::super::fmt_num(*h)),
        );
    }
}

/// Text tab: horizontal position (DIMJUST) and alignment (DIMTIH, DIMTOH).
pub(super) fn text_placement(ui: &mut egui::Ui, st: &mut DimStyle, salt: &str) {
    let positions =
        [("Centered", 0_u8), ("At extension line 1", 1), ("At extension line 2", 2), ("Over extension line 1", 3), ("Over extension line 2", 4)];
    choice(ui, (salt, "just"), crate::tl!("Text horizontal position (DIMJUST)"), &mut st.text_just, &positions);
    let current = TextAlignment::of(st);
    let shown = current.map_or_else(|| crate::tl!("Custom").to_string(), |a| crate::i18n::t(a.name()).to_string());
    let mut picked = None;
    combo(ui, (salt, "align"), crate::tl!("Text alignment (DIMTIH, DIMTOH)"), &shown, |ui| {
        for a in TextAlignment::ALL {
            if ui.selectable_label(current == Some(a), crate::i18n::t(a.name())).clicked() {
                picked = Some(a);
            }
        }
    });
    if let Some(a) = picked {
        a.apply(st);
    }
}

/// Fit tab: what moving the text does (DIMTMOVE) and a dimension line between the extension
/// lines (DIMTOFL).
pub(super) fn fit(ui: &mut egui::Ui, st: &mut DimStyle, salt: &str) {
    let moves = [("Move the dimension line with the text", 0_u8), ("Add a leader to the text", 1), ("Move the text alone", 2)];
    choice(ui, (salt, "tmove"), crate::tl!("When text is moved (DIMTMOVE)"), &mut st.text_move, &moves);
    check(ui, crate::tl!("Draw the dimension line between the extension lines (DIMTOFL)"), &mut st.force_line_inside);
}

/// Tolerances tab: the method, then the values it uses, their precision (DIMTDEC) and zero
/// suppression (DIMTZIN).
pub(super) fn tolerances(ui: &mut egui::Ui, st: &mut DimStyle, salt: &str) {
    let current = st.tolerance_method();
    let mut picked = None;
    combo(ui, (salt, "tolmethod"), crate::tl!("Method"), crate::i18n::t(current.name()), |ui| {
        for m in ToleranceMethod::ALL {
            if ui.selectable_label(current == m, crate::i18n::t(m.name())).clicked() {
                picked = Some(m);
            }
        }
    });
    if let Some(m) = picked {
        st.set_tolerance_method(m);
    }
    let method = st.tolerance_method();
    if matches!(method, ToleranceMethod::None | ToleranceMethod::Basic) {
        return;
    }
    let format = st.linear_unit;
    linear_precision(ui, (salt, "tdec"), crate::tl!("Precision (DIMTDEC)"), &mut st.tol_decimals, format);
    let upper = if method == ToleranceMethod::Symmetrical { crate::tl!("Value (DIMTP)") } else { crate::tl!("Upper value (DIMTP)") };
    num(ui, salt, "tolPlus", upper, &mut st.tol_plus, true);
    if method == ToleranceMethod::Symmetrical {
        st.tol_minus = st.tol_plus;
    } else {
        num(ui, salt, "tolMinus", crate::tl!("Lower value (DIMTM)"), &mut st.tol_minus, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_samples_read_as_the_preset_shows_them() {
        let st = DimStyle::default();
        let sample = |id: &str, drawing: LengthUnit| du::preset_by_id(id).map(|p| preset_sample(p, &st, drawing.into(), false));
        assert_eq!(sample("architectural", LengthUnit::Inch).as_deref(), Some("2'-10 7/16\""));
        assert_eq!(sample("architectural", LengthUnit::Millimeter).as_deref(), Some("2'-10 7/16\""), "converted from millimeters");
        assert_eq!(sample("fractional-inches", LengthUnit::Inch).as_deref(), Some("34 7/16\""));
        assert_eq!(sample("decimal-inches", LengthUnit::Inch).as_deref(), Some("34.438 in"));
        assert_eq!(sample("millimeters", LengthUnit::Inch).as_deref(), Some("874.7 mm"));
        assert_eq!(sample("meters", LengthUnit::Millimeter).as_deref(), Some("0.87 m"));
        // "From a millimeter drawing" measures its sample in millimeters, whatever the drawing.
        assert_eq!(sample("architectural-from-mm", LengthUnit::Inch).as_deref(), Some("2'-10 7/16\""));
        // A unitless drawing: no conversion, so the drawing's number with the mark.
        let unitless = DrawingUnit::of_header(0, false);
        let mm = du::preset_by_id("millimeters").map(|p| preset_sample(p, &st, unitless, false));
        assert_eq!(mm.as_deref(), Some("34.4 mm"));
        let alt = du::alt_preset_by_id("millimeters").map(|p| preset_sample(p, &st, LengthUnit::Inch.into(), true));
        assert_eq!(alt.as_deref(), Some("874.7 mm"));
    }

    #[test]
    fn a_converting_scale_factor_is_spelled_out() {
        let text = conversion(LengthUnit::Inch, LengthUnit::Millimeter, 25.4).unwrap_or_default();
        assert!(text.contains("25.4") && text.contains("DIMLFAC"), "{text}");
        let back = conversion(LengthUnit::Millimeter, LengthUnit::Inch, 1.0 / 25.4).unwrap_or_default();
        assert!(back.contains("1/25.4"), "{back}");
        assert_eq!(conversion(LengthUnit::Inch, LengthUnit::Inch, 1.0), None);
        assert_eq!(conversion(LengthUnit::Inch, LengthUnit::Millimeter, f64::NAN), None);
    }

    #[test]
    fn show_units_offers_marks_for_every_unit() {
        let m = marks();
        assert_eq!(m.len(), du::UNIT_MARKS.len());
        assert!(m.iter().all(|(_, mark)| du::UNIT_MARKS.iter().any(|(x, _)| x == mark)));
    }
}
