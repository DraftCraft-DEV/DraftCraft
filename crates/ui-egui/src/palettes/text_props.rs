//! The Properties palette's Text rows for TEXT and MTEXT: Style, Justify and, for TEXT,
//! Obliquing. They show for one text or several of one type, with the value they share or
//! *VARIES*, and an edit goes to every selected text through `properties.set`.

use draftcraft_doc::{Drawing, EntityKind, HAlign, Handle, VAlign};
use serde_json::{Value, json};

use super::{edit_field, number, prop_row};

/// TEXT's justifications as the palette lists them, as AutoCAD's does: the name shown and the
/// option `properties.set` takes.
const TEXT_JUSTIFY: [(&str, &str); 15] = [
    ("Left", "L"),
    ("Center", "C"),
    ("Right", "R"),
    ("Aligned", "A"),
    ("Middle", "M"),
    ("Fit", "F"),
    ("Top left", "TL"),
    ("Top center", "TC"),
    ("Top right", "TR"),
    ("Middle left", "ML"),
    ("Middle center", "MC"),
    ("Middle right", "MR"),
    ("Bottom left", "BL"),
    ("Bottom center", "BC"),
    ("Bottom right", "BR"),
];

/// MTEXT's attachments 1 to 9: the last nine of TEXT's.
fn mtext_justify() -> &'static [(&'static str, &'static str)] {
    TEXT_JUSTIFY.get(6..).unwrap_or(&[])
}

/// The name of a TEXT's justification in [`TEXT_JUSTIFY`].
fn text_justification(h: HAlign, v: VAlign) -> &'static str {
    let row = match v {
        VAlign::Baseline => 0,
        VAlign::Top => 6,
        VAlign::Middle => 9,
        VAlign::Bottom => 12,
    };
    let i = match h {
        HAlign::Aligned => 3,
        HAlign::Middle => 4,
        HAlign::Fit => 5,
        HAlign::Left => row,
        HAlign::Center => row + 1,
        HAlign::Right => row + 2,
    };
    TEXT_JUSTIFY.get(i).map_or("Left", |j| j.0)
}

/// The name of an MTEXT's attachment (1 to 9).
fn mtext_justification(attach: u8) -> &'static str {
    mtext_justify().get(usize::from(attach.clamp(1, 9) - 1)).map_or("Top left", |j| j.0)
}

/// The value every one of `values` has, or *VARIES*.
fn shared(values: &[String]) -> String {
    match values.first() {
        Some(first) if values.iter().all(|v| v == first) => first.clone(),
        _ => VARIES.to_string(),
    }
}

const VARIES: &str = "*VARIES*";

/// A value as the palette shows it: *VARIES* translated, names from the drawing as they are.
fn shown(value: &str) -> String {
    if value == VARIES { crate::i18n::t(VARIES).to_string() } else { value.to_string() }
}

/// What the selection shares, when it is TEXT only or MTEXT only.
struct Texts {
    styles: Vec<String>,
    justify: Vec<String>,
    /// TEXT's obliquing, in degrees as shown; `None` for MTEXT.
    oblique: Option<Vec<String>>,
    choices: &'static [(&'static str, &'static str)],
}

fn texts(d: &Drawing, sel: &[Handle]) -> Option<Texts> {
    let kinds: Vec<&EntityKind> = sel.iter().filter_map(|h| d.entity(*h)).map(|e| &e.kind).collect();
    let first = kinds.first()?;
    if kinds.iter().all(|k| matches!(k, EntityKind::Text(_))) {
        let all: Vec<_> = kinds.iter().filter_map(|k| if let EntityKind::Text(t) = k { Some(t) } else { None }).collect();
        return Some(Texts {
            styles: all.iter().map(|t| t.style.clone()).collect(),
            justify: all.iter().map(|t| text_justification(t.halign, t.valign).to_string()).collect(),
            oblique: Some(all.iter().map(|t| format!("{:.4}", t.oblique.to_degrees())).collect()),
            choices: &TEXT_JUSTIFY,
        });
    }
    if matches!(first, EntityKind::MText(_)) && kinds.iter().all(|k| matches!(k, EntityKind::MText(_))) {
        let all: Vec<_> = kinds.iter().filter_map(|k| if let EntityKind::MText(t) = k { Some(t) } else { None }).collect();
        return Some(Texts {
            styles: all.iter().map(|t| t.style.clone()).collect(),
            justify: all.iter().map(|t| mtext_justification(t.attach).to_string()).collect(),
            oblique: None,
            choices: mtext_justify(),
        });
    }
    None
}

/// The Text group: Style, Justify and (TEXT) Obliquing of the selected texts, when they are all
/// TEXT or all MTEXT. A change is put in `set` for `properties.set`; a typed obliquing that is no
/// number goes to `bad`.
pub(super) fn rows(
    ui: &mut egui::Ui,
    d: &Drawing,
    sel: &[Handle],
    ids: &[String],
    set: &mut Option<Value>,
    bad: &mut Option<String>,
    group: &dyn Fn(&mut egui::Ui, &str),
) {
    let Some(texts) = texts(d, sel) else { return };
    group(ui, "Text");
    prop_row(ui, "Style", |ui| {
        let current = shared(&texts.styles);
        ui.menu_button(shown(&current), |ui| {
            egui::ScrollArea::vertical().id_salt("properties_text_style_menu").max_height(300.0).show(ui, |ui| {
                for st in &d.text_styles {
                    if ui.button(&st.name).clicked() {
                        *set = Some(json!({ "handles": ids, "textStyle": st.name }));
                        ui.close();
                    }
                }
            });
        });
    });
    prop_row(ui, "Justify", |ui| {
        let current = shared(&texts.justify);
        let label = if current == VARIES { shown(&current) } else { crate::i18n::t(&current).to_string() };
        ui.menu_button(label, |ui| {
            for (name, option) in texts.choices {
                if ui.button(crate::i18n::t(name)).clicked() {
                    *set = Some(json!({ "handles": ids, "justify": option }));
                    ui.close();
                }
            }
        });
    });
    if let Some(oblique) = &texts.oblique {
        prop_row(ui, "Obliquing", |ui| {
            if let Some(f) = number(edit_field(ui, ui.scope_id().with(("oblique", ids)), shown(&shared(oblique))), bad) {
                *set = Some(json!({ "handles": ids, "oblique": f }));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_justification_has_its_name() {
        assert_eq!(text_justification(HAlign::Left, VAlign::Baseline), "Left");
        assert_eq!(text_justification(HAlign::Fit, VAlign::Baseline), "Fit");
        assert_eq!(text_justification(HAlign::Middle, VAlign::Baseline), "Middle");
        assert_eq!(text_justification(HAlign::Center, VAlign::Top), "Top center");
        assert_eq!(text_justification(HAlign::Right, VAlign::Middle), "Middle right");
        assert_eq!(text_justification(HAlign::Left, VAlign::Bottom), "Bottom left");
        for (n, name) in (1..=9).zip([
            "Top left",
            "Top center",
            "Top right",
            "Middle left",
            "Middle center",
            "Middle right",
            "Bottom left",
            "Bottom center",
            "Bottom right",
        ]) {
            assert_eq!(mtext_justification(n), name);
        }
        // A hostile attachment shows as the nearest one.
        assert_eq!(mtext_justification(0), "Top left");
        assert_eq!(mtext_justification(200), "Bottom right");
        // Each option is one `properties.set` and TEXT read back as its name.
        for (name, option) in TEXT_JUSTIFY {
            let (h, v) = match option {
                "L" => (HAlign::Left, VAlign::Baseline),
                "C" => (HAlign::Center, VAlign::Baseline),
                "R" => (HAlign::Right, VAlign::Baseline),
                "A" => (HAlign::Aligned, VAlign::Baseline),
                "M" => (HAlign::Middle, VAlign::Baseline),
                "F" => (HAlign::Fit, VAlign::Baseline),
                o => {
                    let v = match &o[..1] {
                        "T" => VAlign::Top,
                        "M" => VAlign::Middle,
                        _ => VAlign::Bottom,
                    };
                    let h = match &o[1..] {
                        "L" => HAlign::Left,
                        "C" => HAlign::Center,
                        _ => HAlign::Right,
                    };
                    (h, v)
                }
            };
            assert_eq!(text_justification(h, v), name, "{option}");
        }
    }
}
