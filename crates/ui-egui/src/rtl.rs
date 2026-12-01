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
    if !ui.style().right_to_left {
        return add(ui);
    }
    // Right-aligned contents fill the width they are given, and an auto-sized window grows to fit
    // them: given the whole available width, the window would grow without bound. So they are laid
    // out at the width they needed last frame (the widest line), and laid out as usual the first
    // time, which measures it.
    let id = ui.scope_id().with("rtl_body_width");
    let last = ui.ctx().data(|d| d.get_temp::<f32>(id)).filter(|w| w.is_finite() && *w > 0.0);
    let available = ui.available_width();
    let (inner, width) = match last {
        Some(w) => {
            let w = if available.is_finite() { w.min(available) } else { w };
            let r = ui.allocate_ui_with_layout(egui::vec2(w, ui.available_height()), egui::Layout::top_down(egui::Align::Max), add);
            (r.inner, r.response.rect.width())
        }
        None => {
            let r = ui.scope(add);
            (r.inner, r.response.rect.width())
        }
    };
    if width.is_finite() && width > 0.0 {
        ui.ctx().data_mut(|d| d.insert_temp(id, width));
    }
    inner
}

/// A grid (`egui::Grid`) in a dialog. egui cannot lay a grid out in a right-aligned layout inside
/// an auto-sized window (it places it at infinity), so the grid keeps a left-aligned layout of its
/// own; in a right-to-left interface the block it fills sits at the dialog's right edge.
/// `rect`, laid out left to right in `ui`'s strip, reflected inside `ui.max_rect()` when the
/// interface is right to left. For the bars painted by coordinates (status bar, file tabs).
pub fn place(ui: &egui::Ui, rect: egui::Rect) -> egui::Rect {
    crate::ribbon::flip(ui.style().right_to_left, ui.max_rect(), rect)
}

pub fn grid<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    if ui.layout().horizontal_align() == egui::Align::Max {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| ui.with_layout(egui::Layout::top_down(egui::Align::Min), add).inner).inner
    } else {
        add(ui)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `place` reflects a rect inside the strip only when the interface is right to left.
    #[test]
    fn place_reflects_only_right_to_left() {
        let r = egui::Rect::from_min_size(egui::pos2(10.0, 0.0), egui::vec2(20.0, 10.0));
        for rtl in [false, true] {
            let ctx = egui::Context::default();
            ctx.all_styles_mut(|s| s.right_to_left = rtl);
            let input =
                egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 300.0))), ..Default::default() };
            let mut placed = None;
            let mut output = ctx.run_ui(input, |ui| {
                let strip = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(200.0, 10.0));
                ui.scope_builder(egui::UiBuilder::new().max_rect(strip), |ui| placed = Some(place(ui, r)));
            });
            output.textures_delta.clear();
            let expected = if rtl { egui::Rect::from_min_size(egui::pos2(170.0, 0.0), r.size()) } else { r };
            assert_eq!(placed, Some(expected), "rtl = {rtl}");
        }
    }

    /// An unbounded width (an auto-sized window's first pass) does not put anything at infinity.
    #[test]
    fn an_unbounded_width_lays_out_without_nan() {
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|s| s.right_to_left = true);
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 300.0))), ..Default::default() };
        for _ in 0..3 {
            let mut output = ctx.run_ui(input.clone(), |ui| {
                egui::Window::new("auto").resizable(false).show(ui.ctx(), |ui| {
                    body(ui, |ui| {
                        ui.label("Label");
                        ui.horizontal(|ui| {
                            let _ = ui.button("First");
                            let _ = ui.button("Second");
                        });
                    });
                });
            });
            output.textures_delta.clear();
        }
    }

    /// Each kind of widget a dialog holds, in an auto-sized right-to-left window, over several
    /// frames: nothing lands at infinity (egui asserts on a NaN rect).
    #[test]
    fn widgets_in_an_auto_sized_window_stay_finite() {
        type Case = fn(&mut egui::Ui);
        let cases: [(&str, Case); 5] = [
            ("separator", |ui| {
                ui.label("Label");
                ui.separator();
            }),
            ("grid", |ui| {
                grid(ui, |ui| {
                    egui::Grid::new("g").num_columns(2).show(ui, |ui| {
                        let _ = ui.checkbox(&mut true, "One");
                        let _ = ui.checkbox(&mut true, "Two");
                        ui.end_row();
                    })
                });
            }),
            ("indent", |ui| {
                ui.indent("i", |ui| {
                    ui.label("Indented");
                });
            }),
            ("enabled", |ui| {
                ui.add_enabled_ui(true, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("A");
                        let _ = ui.button("B");
                    });
                });
            }),
            ("heading", |ui| {
                ui.heading("Heading");
            }),
        ];
        for (name, case) in cases {
            let ctx = egui::Context::default();
            ctx.all_styles_mut(|s| s.right_to_left = true);
            let input =
                egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))), ..Default::default() };
            for _ in 0..3 {
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let mut output = ctx.run_ui(input.clone(), |ui| {
                        egui::Window::new("w").resizable(false).show(ui.ctx(), |ui| body(ui, case));
                    });
                    output.textures_delta.clear();
                }));
                assert!(r.is_ok(), "{name}");
            }
        }
    }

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
            let (mut long, mut short) = (egui::Rect::NOTHING, egui::Rect::NOTHING);
            let (mut first, mut second) = (egui::Rect::NOTHING, egui::Rect::NOTHING);
            // The first frame measures; the next ones line up on the right.
            for _ in 0..3 {
                let mut output = ctx.run_ui(input.clone(), |ui| {
                    body(ui, |ui| {
                        long = ui.label("A longer line of text").rect;
                        short = ui.label("Label").rect;
                        ui.horizontal(|ui| {
                            first = ui.button("First").rect;
                            second = ui.button("Second").rect;
                        });
                    });
                });
                output.textures_delta.clear();
            }
            if rtl {
                assert!((short.right() - long.right()).abs() < 1.0, "lines end on the same right edge: {short:?} {long:?}");
                assert!(first.left() > second.left(), "the first item is the rightmost: {first:?} {second:?}");
            } else {
                assert!((short.left() - long.left()).abs() < 1.0, "lines start on the same left edge");
                assert!(first.left() < second.left());
            }
        }
    }
}
