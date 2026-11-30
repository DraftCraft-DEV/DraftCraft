//! Right-to-left interfaces (العربية, עברית, فارسی, اردو, پښتو, ދިވެހި): egui's own chrome mirrors
//! through [`egui::Style::right_to_left`] (menus and submenus, scroll bars, window title bars,
//! collapsing headers, combo boxes), and a dialog's contents line up on the right with
//! [`body`]. The drawing, coordinates, numbers and the command line's input stay left to right.

/// Whether `language` is written right to left.
pub fn is_rtl(language: &str) -> bool {
    matches!(language, "ar" | "he" | "fa" | "ur" | "ps" | "dv")
}

/// Lay out a dialog's contents from the right in a right-to-left interface: labels and controls
/// line up on the right edge and every row (`ui.horizontal`) runs right to left. Left to right
/// otherwise, unchanged.
pub fn body<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    if ui.style().right_to_left { ui.with_layout(egui::Layout::top_down(egui::Align::Max), add).inner } else { add(ui) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_right_to_left_languages() {
        for l in ["ar", "he", "fa", "ur", "ps", "dv"] {
            assert!(is_rtl(l), "{l}");
        }
        for l in ["en", "it", "zh", "ru", "es-419", "ja", "hi", "am"] {
            assert!(!is_rtl(l), "{l}");
        }
    }

    /// In a right-to-left interface a dialog's label sits at the right edge and a row's first
    /// item is its rightmost; left to right it is unchanged.
    #[test]
    fn a_body_lines_up_on_the_right_only_right_to_left() {
        for rtl in [false, true] {
            let ctx = egui::Context::default();
            ctx.all_styles_mut(|s| s.right_to_left = rtl);
            let input =
                egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 300.0))), ..Default::default() };
            let mut label = egui::Rect::NOTHING;
            let (mut first, mut second) = (egui::Rect::NOTHING, egui::Rect::NOTHING);
            let mut output = ctx.run_ui(input, |ui| {
                body(ui, |ui| {
                    label = ui.label("Label").rect;
                    ui.horizontal(|ui| {
                        first = ui.button("First").rect;
                        second = ui.button("Second").rect;
                    });
                });
            });
            output.textures_delta.clear();
            if rtl {
                assert!(label.right() > 300.0, "on the right: {label:?}");
                assert!(first.left() > second.left(), "the first item is the rightmost");
            } else {
                assert!(label.left() < 100.0, "on the left: {label:?}");
                assert!(first.left() < second.left());
            }
        }
    }
}
