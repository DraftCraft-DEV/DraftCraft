//! Properties rows for selected dimensions: the text style, the number format (unit format,
//! precision, fraction format, unit shown) and the tolerance method, for one dimension or
//! several (`*VARIES*` where they differ). A pick goes to `properties.set`, which writes it as
//! each dimension's own standard DIMSTYLE override (DSTYLE in DWG and DXF).

use draftcraft_doc::dimunits::{self as du, ToleranceMethod};
use draftcraft_doc::{DimStyle, Drawing, EntityKind, Handle};
use serde_json::{Value, json};

use super::prop_row;

/// The DIMLUNIT formats: (name, value).
const FORMATS: [(&str, u8); 6] = [("Scientific", 1), ("Decimal", 2), ("Engineering", 3), ("Architectural", 4), ("Fractional", 5), ("Windows", 6)];
/// The DIMFRAC stackings: (name, value).
const FRACTIONS: [(&str, u8); 3] = [("Horizontal stack", 0), ("Diagonal stack", 1), ("Not stacked", 2)];

const VARIES: &str = "*VARIES*";

/// Each selected dimension's style with its own overrides.
pub(super) fn styles(d: &Drawing, sel: &[Handle]) -> Vec<DimStyle> {
    sel.iter()
        .filter_map(|h| match d.entity(*h).map(|e| &e.kind) {
            Some(EntityKind::Dimension(dm)) => Some(d.dim_style(&dm.style).cloned().unwrap_or_default().with_overrides(&dm.overrides)),
            _ => None,
        })
        .collect()
}

/// Whether every selected object is a dimension.
pub(super) fn dimensions_only(d: &Drawing, sel: &[Handle]) -> bool {
    !sel.is_empty() && sel.iter().all(|h| d.entity(*h).is_some_and(|e| matches!(e.kind, EntityKind::Dimension(_))))
}

/// The value every style gives, or `None` when they differ.
fn common<T: PartialEq>(sts: &[DimStyle], f: impl Fn(&DimStyle) -> T) -> Option<T> {
    let mut it = sts.iter().map(f);
    let first = it.next()?;
    it.all(|v| v == first).then_some(first)
}

/// A drop-down row of `(label, value)` choices showing `shown`; returns the value picked.
fn menu_row<T: Copy>(ui: &mut egui::Ui, label: &str, shown: &str, items: &[(String, T)]) -> Option<T> {
    let mut picked = None;
    prop_row(ui, label, |ui| {
        ui.menu_button(shown, |ui| {
            for (l, v) in items {
                if ui.button(l).clicked() {
                    picked = Some(*v);
                    ui.close();
                }
            }
        });
    });
    picked
}

fn name_of<T: PartialEq>(list: &[(&'static str, T)], v: Option<T>) -> String {
    v.and_then(|v| list.iter().find(|(_, x)| *x == v)).map_or_else(|| crate::i18n::t(VARIES).to_string(), |(l, _)| crate::i18n::t(l).to_string())
}

/// The rows, under `group` headings, for the dimensions `sel` (all of the selection's
/// dimensions); a pick sets `set` to the `properties.set` request for `ids`.
pub(super) fn format_rows(
    ui: &mut egui::Ui,
    d: &Drawing,
    sel: &[Handle],
    ids: &[String],
    set: &mut Option<Value>,
    group: &dyn Fn(&mut egui::Ui, &str),
) {
    let sts = styles(d, sel);
    if sts.is_empty() {
        return;
    }
    let varies = || crate::i18n::t(VARIES).to_string();
    let mut send = |key: &str, v: Value| *set = Some(json!({ "handles": ids, key: v }));

    group(ui, "Text");
    let style = common(&sts, |s| s.text_style.clone()).unwrap_or_else(varies);
    let text_styles: Vec<(String, usize)> = d.text_styles.iter().enumerate().map(|(i, s)| (s.name.clone(), i)).collect();
    if let Some(i) = menu_row(ui, "Text style", &style, &text_styles)
        && let Some(s) = d.text_styles.get(i)
    {
        send("textStyle", json!(s.name));
    }

    group(ui, "Primary Units");
    let format = common(&sts, |s| s.linear_unit);
    let formats: Vec<(String, u8)> = FORMATS.iter().map(|(l, v)| (crate::i18n::t(l).to_string(), *v)).collect();
    if let Some(v) = menu_row(ui, "Unit format", &name_of(&FORMATS, format), &formats) {
        send("unitFormat", json!(v));
    }
    // Precision reads in the format the dimensions share (the first one's when they differ, so a
    // DIMDEC they share shows in it rather than as varying).
    let shown_format = format.or_else(|| sts.first().map(|s| s.linear_unit)).unwrap_or(2);
    let decimals = common(&sts, |s| s.decimals);
    let shown = decimals.map_or_else(varies, |n| du::linear_precision_label(shown_format, n));
    let precisions: Vec<(String, u8)> = (0..=8).map(|n| (du::linear_precision_label(shown_format, n), n)).collect();
    if let Some(n) = menu_row(ui, "Precision", &shown, &precisions) {
        send("precision", json!(n));
    }
    if sts.iter().any(|s| matches!(s.linear_unit, 4 | 5)) {
        let fractions: Vec<(String, u8)> = FRACTIONS.iter().map(|(l, v)| (crate::i18n::t(l).to_string(), *v)).collect();
        if let Some(v) = menu_row(ui, "Fraction format", &name_of(&FRACTIONS, common(&sts, |s| s.fraction_format)), &fractions) {
            send("fractionFormat", json!(v));
        }
    }
    // Show units: the mark after the measurement; Architectural and Engineering print their own.
    if sts.iter().all(|s| du::format_marks_units(s.linear_unit)) {
        prop_row(ui, "Show units", |ui| super::read_only(ui, "Feet and inch marks"));
    } else {
        let mark = common(&sts, |s| du::unit_mark(&s.post));
        let shown = match mark {
            None => varies(),
            Some(None) => crate::i18n::t("Off").to_string(),
            Some(Some(m)) => m.trim().to_string(),
        };
        let marks: Vec<(String, &str)> = std::iter::once((crate::i18n::t("Off").to_string(), ""))
            .chain(du::UNIT_MARKS.iter().map(|(m, u)| (format!("{} ({})", crate::i18n::t(u.name()), m.trim()), *m)))
            .collect();
        if let Some(m) = menu_row(ui, "Show units", &shown, &marks) {
            send("unitMark", json!(m));
        }
    }

    group(ui, "Tolerances");
    let methods: Vec<(String, ToleranceMethod)> = ToleranceMethod::ALL.iter().map(|m| (crate::i18n::t(m.name()).to_string(), *m)).collect();
    let shown = common(&sts, DimStyle::tolerance_method).map_or_else(varies, |m| crate::i18n::t(m.name()).to_string());
    if let Some(m) = menu_row(ui, "Tolerance method", &shown, &methods) {
        send("toleranceMethod", json!(m.id()));
    }
}

/// Several dimensions: their dimension style, then [`format_rows`].
pub(super) fn several(ui: &mut egui::Ui, d: &Drawing, sel: &[Handle], ids: &[String], set: &mut Option<Value>, group: &dyn Fn(&mut egui::Ui, &str)) {
    group(ui, "Dimension");
    let names = sel.iter().filter_map(|h| match d.entity(*h).map(|e| &e.kind) {
        Some(EntityKind::Dimension(dm)) => Some(dm.style.clone()),
        _ => None,
    });
    let names: Vec<String> = names.collect();
    let style = match names.split_first() {
        Some((first, rest)) if rest.iter().all(|n| n == first) => first.clone(),
        _ => crate::i18n::t(VARIES).to_string(),
    };
    prop_row(ui, "Dim style", |ui| {
        if let Some(n) = super::pick_menu(ui, &style, d.dim_styles.iter().map(|st| st.name.clone())) {
            *set = Some(json!({ "handles": ids, "dimStyle": n }));
        }
    });
    format_rows(ui, d, sel, ids, set, group);
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn several_dimensions_share_a_value_or_vary() {
        let a = DimStyle::default();
        let b = DimStyle { linear_unit: 4, ..DimStyle::default() };
        assert_eq!(common(&[a.clone(), a.clone()], |s| s.linear_unit), Some(2));
        assert_eq!(common(&[a.clone(), b], |s| s.linear_unit), None);
        assert_eq!(common(&[], |s: &DimStyle| s.linear_unit), None);
        assert_eq!(name_of(&FORMATS, Some(4)), "Architectural");
        assert_eq!(name_of(&FORMATS, None), "*VARIES*");
    }
}
