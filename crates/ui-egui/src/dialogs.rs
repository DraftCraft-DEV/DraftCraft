//! Dialogs: Drafting Settings, Drawing Units, About, command reference, blocks; dispatches the
//! Layer Properties Manager ([`crate::layers`]), Quick Select ([`crate::quick`]), Parameters
//! Manager ([`crate::parametric`]) and the style and settings managers ([`crate::managers`]).

use egui::{RichText, vec2};
use serde_json::json;

use crate::CadApp;
use crate::theme::Tokens;

pub fn show(app: &mut CadApp, ctx: &egui::Context) {
    crate::mtext_editor::show(app, ctx);
    crate::palettes::blocks::prompt_browse(app);
    crate::attentry::show(app, ctx);
    crate::quick::quick_properties(app, ctx);
    crate::start_recent::properties(app, ctx);
    let Some(d) = app.ui.dialog.clone() else {
        app.ui.dialog_return = None;
        return;
    };
    // A return belongs to the dialog it was opened with; another dialog in its place drops it.
    if app.ui.dialog_return.as_ref().is_some_and(|(child, _)| *child != d) {
        app.ui.dialog_return = None;
    }
    let mut open = true;
    match d.as_str() {
        "spacemouse" => crate::spacemouse::dialog(app, ctx, &mut open),
        "language" => language(app, ctx, &mut open),
        "layers" => crate::layers::dialog(app, ctx, &mut open),
        "objectscale" => crate::objscale::dialog(app, ctx, &mut open),
        "qselect" => crate::quick::qselect_dialog(app, ctx, &mut open),
        "attach.image" => crate::attachdialog::image_dialog(app, ctx, &mut open),
        "attach.pdf" => crate::attachdialog::pdf_dialog(app, ctx, &mut open),
        "parameters" => crate::parametric::parameters_dialog(app, ctx, &mut open),
        "dsettings" => dsettings(app, ctx, &mut open),
        "units" => units(app, ctx, &mut open),
        "hatch" => crate::hatchdlg::dialog(app, ctx, &mut open),
        "field" => crate::fielddlg::dialog(app, ctx, &mut open),
        "block" => crate::blockdlg::block_dialog(app, ctx, &mut open),
        "wblock" => crate::blockdlg::wblock_dialog(app, ctx, &mut open),
        "aliasedit" => crate::aliasdlg::dialog(app, ctx, &mut open),
        "find" => crate::finddlg::dialog(app, ctx, &mut open),
        "about" => about(ctx, &mut open),
        #[cfg(not(target_arch = "wasm32"))]
        "agents" => crate::agents::dialog(app, ctx, &mut open),
        "preview" => crate::exchange::dialog(app, ctx, &mut open),
        "commands" => commands(app, ctx, &mut open),
        "blocks" => blocks(app, ctx, &mut open),
        "bedit" => crate::bedit::dialog(app, ctx, &mut open),
        "authoring" => crate::bedit::authoring_dialog(app, ctx, &mut open),
        "stylesmanager" => crate::plotstyles::dialog(app, ctx, &mut open),
        "cui" => crate::workspaces::dialog(app, ctx, &mut open),
        o if o == "options" || o.starts_with("options:") => crate::options::dialog(app, ctx, o, &mut open),
        other => crate::managers::dialog(app, ctx, other, &mut open),
    }
    // A dialog that closed by opening another (Plot Preview back to Plot) keeps the new one.
    if !open {
        closed(app, &d);
    }
}

/// Dialog `d` closed: unless it opened another, the one it was opened from shows again (Text
/// Style back to Dimension Style), or none.
fn closed(app: &mut CadApp, d: &str) {
    if app.ui.dialog.as_deref() == Some(d) {
        app.ui.dialog = app.ui.dialog_return.take().filter(|(child, _)| child == d).map(|(_, parent)| parent);
    }
}

/// Drafting Settings window: snap/grid modes and spacing, isometric snap, polar tracking, object
/// snaps and dynamic input, on four tabs as AutoCAD's, editing the session settings directly.
fn dsettings(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) {
    use crate::ui_kit;
    let settings = app.session.drafting_settings();
    let (mut snapunit, mut gridunit) = (settings.snapunit, settings.gridunit);
    egui::Window::new(crate::tl!("Drafting Settings")).id(egui::Id::unique("Drafting Settings")).open(open).resizable(false).collapsible(false).show(
        ctx,
        |ui| {
            crate::rtl::body(ui, |ui| {
                ui.set_width(500.0);
                let tab_id = egui::Id::unique("dsettings_tab");
                let mut tab = ui_kit::tab_state(ui, tab_id);
                ui_kit::tabs(
                    ui,
                    &mut tab,
                    &[crate::tl!("Snap and Grid"), crate::tl!("Polar Tracking"), crate::tl!("Object Snap"), crate::tl!("Dynamic Input")],
                );
                ui_kit::set_tab_state(ui, tab_id, tab);
                ui.add_space(8.0);
                // The tallest tab's height for all, so the window doesn't jump between tabs.
                ui.set_min_height(430.0);
                let s = &mut app.session.settings;
                match tab {
                    0 => snap_and_grid(ui, s, &mut snapunit, &mut gridunit),
                    1 => polar_tracking(ui, s),
                    2 => object_snap(ui, s),
                    _ => dynamic_input(ui, s),
                }
            })
        },
    );
    // Drawing edits go through the same command as the CLI, including dirty state and undo.
    for (name, before, after) in [("SNAPUNIT", settings.snapunit, snapunit), ("GRIDUNIT", settings.gridunit, gridunit)] {
        if before != after {
            let _ = app.run("setvar", json!({ "name": name, "value": [after.x, after.y] }));
        }
    }
}

/// A number field for a distance.
fn distance(ui: &mut egui::Ui, value: &mut f64, min: f64, label: egui::Id) {
    ui.add(egui::DragValue::new(value).speed(0.05).range(min..=1e6).clamp_existing_to_range(false).min_decimals(1)).labelled_by(label);
}

/// Drafting Settings, Snap and Grid: SNAPMODE, SNAPSTYL, SNAPUNIT, SNAPTYPE, POLARDIST, GRIDMODE,
/// GRIDUNIT and GRIDMAJOR.
fn snap_and_grid(ui: &mut egui::Ui, s: &mut draftcraft_engine::Settings, snapunit: &mut draftcraft_geom::Vec2, gridunit: &mut draftcraft_geom::Vec2) {
    use crate::ui_kit;
    ui_kit::section(ui, crate::tl!("Snap"), |ui| {
        ui_kit::toggle(ui, &mut s.snapmode, crate::tl!("Snap On (F9)"));
        ui_kit::divider(ui);
        ui.horizontal(|ui| {
            let x_label = ui.label(crate::tl!("Snap X spacing"));
            distance(ui, &mut snapunit.x, 0.0001, x_label.id);
            ui.add_space(8.0);
            let y_label = ui.label(crate::tl!("Y"));
            distance(ui, &mut snapunit.y, 0.0001, y_label.id);
        });
        // SNAPSTYL: the isometric snap and grid (ISODRAFT).
        ui.horizontal(|ui| {
            ui.radio_value(&mut s.isodraft, false, crate::tl!("Rectangular snap"));
            ui.radio_value(&mut s.isodraft, true, crate::tl!("Isometric snap"));
        });
        // SNAPTYPE and POLARDIST.
        ui.horizontal(|ui| {
            ui.label(crate::tl!("Snap type"));
            ui.radio_value(&mut s.polarsnap, false, crate::tl!("Grid snap"));
            ui.radio_value(&mut s.polarsnap, true, crate::tl!("PolarSnap"));
        });
        ui.add_enabled_ui(s.polarsnap, |ui| {
            ui.horizontal(|ui| {
                let label = ui.label(crate::tl!("Polar distance"));
                ui.add(egui::DragValue::new(&mut s.polardist).speed(0.05).range(0.0..=1e6).min_decimals(1)).labelled_by(label.id);
            });
        });
    });
    ui_kit::section(ui, crate::tl!("Grid"), |ui| {
        ui_kit::toggle(ui, &mut s.gridmode, crate::tl!("Grid On (F7)"));
        ui_kit::divider(ui);
        ui.horizontal(|ui| {
            let grid_label = ui.label(crate::tl!("Grid spacing"));
            distance(ui, &mut gridunit.x, 0.0, grid_label.id);
            ui.add_space(8.0);
            let major_label = ui.label(crate::tl!("Major line every"));
            ui.add(egui::DragValue::new(&mut s.gridmajor).range(1..=100)).labelled_by(major_label.id);
        });
    });
}

/// Drafting Settings, Polar Tracking: POLARMODE, POLARANG, the additional angles and the
/// tracking options, and Ortho, which Polar Tracking turns off.
fn polar_tracking(ui: &mut egui::Ui, s: &mut draftcraft_engine::Settings) {
    use crate::ui_kit;
    use draftcraft_engine::snap::tracking::polarmode;
    /// A radio button for POLARMODE `bit` being `on`.
    fn flag(ui: &mut egui::Ui, flags: &mut u32, bit: u32, on: bool, label: &str) {
        if ui.radio((*flags & bit != 0) == on, label).clicked() {
            *flags = if on { *flags | bit } else { *flags & !bit };
        }
    }
    ui_kit::section(ui, "", |ui| {
        ui_kit::toggle(ui, &mut s.polarmode, crate::tl!("Polar Tracking On (F10)"));
        ui_kit::toggle(ui, &mut s.orthomode, crate::tl!("Ortho (F8)"));
    });
    ui_kit::section(ui, crate::tl!("Polar Angle Settings"), |ui| {
        // POLARANG is held in radians and 15 or 30 come back as 14.999999999999998: round like
        // the additional angles, and write back only a newly picked angle.
        let current = (s.polarang.to_degrees() * 1e6).round() / 1e6;
        let mut deg = current;
        ui.horizontal(|ui| {
            let label = ui.label(crate::tl!("Increment angle"));
            let combo = craft_ui::ComboBox::from_id_salt("polarang").width(110.0).selected_text(format!("{deg}")).show_ui(ui, |ui| {
                for a in [90.0, 45.0, 30.0, 22.5, 18.0, 15.0, 10.0, 5.0] {
                    ui.selectable_value(&mut deg, a, format!("{a}"));
                }
            });
            combo.response.labelled_by(label.id);
        });
        if deg != current {
            s.polarang = deg.to_radians();
        }
        ui_kit::divider(ui);
        let mut additional = s.polar_flags & polarmode::ADDITIONAL != 0;
        ui.horizontal(|ui| {
            let additional_label = ui.checkbox(&mut additional, crate::tl!("Additional angles"));
            if additional_label.changed() {
                s.polar_flags ^= polarmode::ADDITIONAL;
            }
            // The list as typed (degrees separated by `;`), kept while it doesn't parse yet.
            let id = ui.scope_id().with("polaraddang");
            let shown = draftcraft_engine::sysvars::format_angle_list(&s.polaraddang);
            let mut text = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| shown.clone());
            let resp = ui
                .add_enabled(additional, egui::TextEdit::singleline(&mut text).desired_width(ui.available_width()).hint_text("45; 135"))
                .labelled_by(additional_label.id);
            if resp.changed()
                && let Some(angles) = draftcraft_engine::sysvars::parse_angle_list(&text)
            {
                s.polaraddang = angles;
            }
            if resp.has_focus() {
                ui.data_mut(|d| d.insert_temp(id, text));
            } else {
                ui.data_mut(|d| d.remove::<String>(id));
            }
        });
    });
    ui_kit::section(ui, crate::tl!("Object Snap Tracking Settings"), |ui| {
        flag(ui, &mut s.polar_flags, polarmode::TRACK_POLAR, false, crate::tl!("Track orthogonally only"));
        flag(ui, &mut s.polar_flags, polarmode::TRACK_POLAR, true, crate::tl!("Track using all polar angle settings"));
    });
    ui_kit::section(ui, crate::tl!("Polar angle measurement"), |ui| {
        ui.horizontal(|ui| {
            flag(ui, &mut s.polar_flags, polarmode::RELATIVE, false, crate::tl!("Absolute"));
            flag(ui, &mut s.polar_flags, polarmode::RELATIVE, true, crate::tl!("Relative to last segment"));
        });
    });
}

/// Drafting Settings, Object Snap: OSMODE, one tile per mode with the symbol it is marked with.
fn object_snap(ui: &mut egui::Ui, s: &mut draftcraft_engine::Settings) {
    use crate::ui_kit;
    use draftcraft_engine::snap::mode;
    ui_kit::section(ui, "", |ui| {
        ui.horizontal(|ui| {
            let mut on = s.osmode & mode::OFF == 0;
            if ui_kit::toggle(ui, &mut on, crate::tl!("Object Snap On (F3)")).changed() {
                if on {
                    s.osmode &= !mode::OFF;
                } else {
                    s.osmode |= mode::OFF;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(crate::tl!("Clear All")).clicked() {
                    for (bit, _) in mode::ALL {
                        s.osmode &= !bit;
                    }
                }
                if ui.button(crate::tl!("Select All")).clicked() {
                    for (bit, _) in mode::ALL {
                        s.osmode |= bit;
                    }
                }
            });
        });
    });
    ui_kit::section(ui, crate::tl!("Object snap modes"), |ui| {
        let enabled = s.osmode & mode::OFF == 0;
        let width = (ui.available_width() - 8.0) / 2.0;
        for pair in mode::ALL.chunks(2) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                for (bit, name) in pair {
                    let mut v = s.osmode & bit != 0;
                    if snap_tile(ui, &mut v, *bit, crate::i18n::t(name), width, enabled).changed() {
                        if v {
                            s.osmode |= bit;
                        } else {
                            s.osmode &= !bit;
                        }
                    }
                }
            });
        }
    });
}

/// One object snap mode: its symbol, its name and a check mark when on. Dim while object snaps
/// are off (F3), when the modes are kept but not used.
fn snap_tile(ui: &mut egui::Ui, on: &mut bool, mode: u32, name: &str, width: f32, enabled: bool) -> egui::Response {
    let t = Tokens::get();
    let (rect, mut resp) = ui.allocate_exact_size(vec2(width, 28.0), egui::Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let value = *on;
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, value, name));
    let p = ui.painter();
    let fade = |c: egui::Color32| if enabled { c } else { c.gamma_multiply(0.55) };
    if *on {
        p.rect_filled(rect, 6.0, fade(t.accent.gamma_multiply(0.16)));
        p.rect_stroke(rect, 6.0, egui::Stroke::new(1.0, fade(t.accent.gamma_multiply(0.5))), egui::StrokeKind::Inside);
    } else if resp.hovered() {
        p.rect_filled(rect, 6.0, t.control_hover.gamma_multiply(0.35));
    }
    let symbol = rect.left_center() + vec2(16.0, 0.0);
    let color = if *on { fade(t.snap) } else { t.text_faint.gamma_multiply(0.7) };
    crate::ui_kit::snap_symbol(p, symbol, mode, 5.0, egui::Stroke::new(1.6, color));
    let text = if *on { fade(t.text) } else { t.text_dim };
    p.with_clip_rect(rect.shrink(2.0)).text(rect.left_center() + vec2(32.0, 0.0), egui::Align2::LEFT_CENTER, name, crate::theme::body(), text);
    if *on {
        let c = rect.right_center() + vec2(-14.0, 0.0);
        p.line(vec![c + vec2(-4.5, 0.0), c + vec2(-1.5, 3.5), c + vec2(4.5, -3.5)], egui::Stroke::new(1.8, fade(t.accent)));
    }
    resp
}

/// Drafting Settings, Dynamic Input: DYNMODE, the format of second points (DYNPIFORMAT,
/// DYNPICOORDS) and the prompt beside the cursor (DYNPROMPT).
fn dynamic_input(ui: &mut egui::Ui, s: &mut draftcraft_engine::Settings) {
    use crate::ui_kit;
    ui_kit::section(ui, "", |ui| {
        ui_kit::toggle(ui, &mut s.dynmode, crate::tl!("Enable Dynamic Input (F12)"));
    });
    ui.add_enabled_ui(s.dynmode, |ui| {
        ui_kit::section(ui, crate::tl!("Second and next points:"), |ui| {
            ui.horizontal(|ui| {
                ui.radio_value(&mut s.dynpi_cartesian, false, crate::tl!("Polar (distance < angle)"));
                ui.radio_value(&mut s.dynpi_cartesian, true, crate::tl!("Cartesian (x, y)"));
            });
            ui.horizontal(|ui| {
                ui.radio_value(&mut s.dynpi_absolute, false, crate::tl!("Relative"));
                ui.radio_value(&mut s.dynpi_absolute, true, crate::tl!("Absolute"));
            });
        });
        ui_kit::section(ui, "", |ui| {
            // DYNPROMPT: the prompt and its options (Down Arrow) beside the cursor.
            ui_kit::toggle(ui, &mut s.dynprompt, crate::tl!("Show command prompting near the crosshairs"));
        });
    });
}

/// LUNITS values in the order the Type list shows them.
const LENGTH_TYPES: [(i64, &str); 5] = crate::chrome::units::LENGTH_FORMATS;
/// AUNITS values.
const ANGLE_TYPES: [(i64, &str); 5] = [(0, "Decimal Degrees"), (1, "Deg/Min/Sec"), (2, "Grads"), (3, "Radians"), (4, "Surveyor's Units")];
/// INSUNITS names, indexed by value (DXF Reference, header group code 70).
pub(crate) const INSERTION_UNITS: [&str; 25] = [
    "Unitless",
    "Inches",
    "Feet",
    "Miles",
    "Millimeters",
    "Centimeters",
    "Meters",
    "Kilometers",
    "Microinches",
    "Mils",
    "Yards",
    "Angstroms",
    "Nanometers",
    "Microns",
    "Decimeters",
    "Decameters",
    "Hectometers",
    "Gigameters",
    "Astronomical Units",
    "Light Years",
    "Parsecs",
    "US Survey Feet",
    "US Survey Inch",
    "US Survey Yard",
    "US Survey Mile",
];

/// A combo box over `(value, label)` options.
fn pick(ui: &mut egui::Ui, salt: &str, value: &mut i64, options: &[(i64, String)]) {
    let current = options.iter().find(|o| o.0 == *value).map(|o| o.1.clone()).unwrap_or_default();
    craft_ui::ComboBox::from_id_salt(salt).selected_text(current).width(180.0).show_ui(ui, |ui| {
        for (k, label) in options {
            ui.selectable_value(value, *k, label);
        }
    });
}

/// Length precision choices for a LUNITS format. Architectural (4) and Fractional (5) step through
/// binary fractions of an inch (LUPREC n is 1/2^n, 0 is whole inches); the other formats show a decimal sample.
fn length_precisions(lunits: i64) -> Vec<(i64, String)> {
    use draftcraft_engine::units::format_distance;
    if matches!(lunits, 4 | 5) {
        (0..=8).map(|p| (p, if p == 0 { "1\"".to_string() } else { format!("1/{}\"", 1i64 << p) })).collect()
    } else {
        (0..=8).map(|p| (p, format_distance(1.5, lunits, p))).collect()
    }
}

/// Drawing Units (UNITS): edits a copy of LUNITS/LUPREC/AUNITS/AUPREC/INSUNITS and applies it
/// through the `units` command on OK.
fn units(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) {
    use draftcraft_engine::units::{format_angle, format_distance};
    let id = egui::Id::unique("units_dialog_values");
    let mut v = ctx.data_mut(|d| d.get_temp::<[i64; 5]>(id)).unwrap_or_else(|| {
        app.session
            .doc()
            .map(|d| {
                let h = &d.header;
                [h.i64("LUNITS", 2), h.i64("LUPREC", 4), h.i64("AUNITS", 0), h.i64("AUPREC", 0), h.i64("INSUNITS", 1)]
            })
            .unwrap_or([2, 4, 0, 0, 1])
    });
    let (mut apply, mut cancel) = (false, false);
    egui::Window::new("Drawing Units").open(open).resizable(false).collapsible(false).show(ctx, |ui| {
        crate::rtl::body(ui, |ui| {
            let [lu, lp, au, ap, ins] = &mut v;
            let types = |t: &[(i64, &str)]| t.iter().map(|(k, l)| (*k, l.to_string())).collect::<Vec<_>>();
            crate::rtl::grid(ui, |ui| {
                egui::Grid::new("units_grid").num_columns(2).spacing(vec2(12.0, 6.0)).show(ui, |ui| {
                    ui.strong("Length");
                    ui.end_row();
                    ui.label("Type");
                    pick(ui, "units_lunits", lu, &types(&LENGTH_TYPES));
                    ui.end_row();
                    ui.label("Precision");
                    pick(ui, "units_luprec", lp, &length_precisions(*lu));
                    ui.end_row();
                    ui.strong("Angle");
                    ui.end_row();
                    ui.label("Type");
                    pick(ui, "units_aunits", au, &types(&ANGLE_TYPES));
                    ui.end_row();
                    ui.label("Precision");
                    pick(ui, "units_auprec", ap, &(0..=8).map(|p| (p, format_angle(45f64.to_radians(), *au, p))).collect::<Vec<_>>());
                    ui.end_row();
                    ui.strong("Insertion scale");
                    ui.end_row();
                    ui.label("Units to scale inserted content");
                    let names = INSERTION_UNITS.iter().enumerate().map(|(k, l)| (k as i64, l.to_string())).collect::<Vec<_>>();
                    pick(ui, "units_insunits", ins, &names);
                    ui.end_row();
                    ui.strong("Sample output");
                    ui.end_row();
                    ui.label("");
                    ui.label(format!("{},{},{}", format_distance(1.5, *lu, *lp), format_distance(2.0039, *lu, *lp), format_distance(0.0, *lu, *lp)));
                    ui.end_row();
                    ui.label("");
                    ui.label(format_angle(45f64.to_radians(), *au, *ap));
                    ui.end_row();
                })
            });
            ui.separator();
            ui.horizontal(|ui| {
                apply = ui.button("OK").clicked();
                cancel = ui.button("Cancel").clicked();
            });
        })
    });
    if apply {
        let [lu, lp, au, ap, ins] = v;
        let _ = app.run("units", json!({ "lunits": lu, "luprec": lp, "aunits": au, "auprec": ap, "insunits": ins }));
    }
    if apply || cancel || !*open {
        ctx.data_mut(|d| d.remove::<[i64; 5]>(id));
        *open = false;
    } else {
        ctx.data_mut(|d| d.insert_temp(id, v));
    }
}

/// About window: version, licence and project links.
fn about(ctx: &egui::Context, open: &mut bool) {
    let t = Tokens::get();
    egui::Window::new(crate::tl!("About DraftCraft"))
        .id(egui::Id::unique("About DraftCraft"))
        .open(open)
        .default_width(420.0)
        .resizable(false)
        .collapsible(false)
        .show(ctx, |ui| {
            crate::rtl::body(ui, |ui| {
                ui.horizontal(|ui| {
                    crate::brand::show(ui, 64.0);
                    ui.vertical(|ui| {
                        ui.add_space(8.0);
                        ui.heading(crate::tl!("DraftCraft"));
                        ui.label(crate::tf!("Version {version}", version = env!("CARGO_PKG_VERSION")));
                    });
                });
                ui.label(crate::tl!("Computer-aided design and drafting: an open-source, clean-room CAD application written in pure Rust."));
                ui.add_space(6.0);
                ui.label(crate::tl!("Copyright (c) 2026 DraftCraft Engineering Ventures, founded by SkryxDev and WithShalom Studios."));
                ui.hyperlink_to("draftcraft.dev", "https://draftcraft.dev");
                ui.hyperlink_to("github.com/DraftCraft-DEV/DraftCraft", "https://github.com/DraftCraft-DEV/DraftCraft");
                ui.hyperlink_to("Discord", "https://discord.gg/YgRK8Eww9x");
                ui.add_space(6.0);
                ui.label(RichText::new(crate::tl!("MIT OR Apache-2.0. Not affiliated with Autodesk, Inc.")).small().color(t.text_faint));
                ui.label(
                    RichText::new(crate::tl!("DraftCraft and the DraftCraft logo are trademarks of DraftCraft Engineering Ventures."))
                        .small()
                        .color(t.text_faint),
                );
            })
        });
}

/// Command Reference window; filters commands by id or label (English or translated) and starts the clicked command after closing the dialog.
fn commands(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) {
    let mut start = None;
    egui::Window::new(crate::tl!("Command Reference")).id(egui::Id::unique("Command Reference")).open(open).default_size(vec2(640.0, 480.0)).show(
        ctx,
        |ui| {
            let id = ui.scope_id().with("cmdfilter");
            let mut filter = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_default();
            ui.horizontal(|ui| {
                let label = ui.label(crate::tl!("Filter"));
                ui.text_edit_singleline(&mut filter).labelled_by(label.id);
            });
            ui.data_mut(|d| d.insert_temp(id, filter.clone()));
            let f = filter.to_lowercase();
            egui::ScrollArea::vertical().show(ui, |ui| {
                crate::rtl::body(ui, |ui| {
                    crate::rtl::grid(ui, |ui| {
                        egui::Grid::new("cmdref").striped(true).num_columns(3).show(ui, |ui| {
                            for c in draftcraft_engine::command_specs() {
                                if !f.is_empty()
                                    && !c.id.contains(&f)
                                    && !c.label.to_ascii_lowercase().contains(&f)
                                    && !crate::i18n::t(c.label).to_lowercase().contains(&f)
                                {
                                    continue;
                                }
                                if ui.link(c.id.to_ascii_uppercase()).clicked() {
                                    start = Some(c.id);
                                }
                                ui.label(crate::i18n::t(c.label));
                                ui.label(
                                    RichText::new(if c.aliases.is_empty() { String::new() } else { c.aliases.join(", ").to_ascii_uppercase() })
                                        .small(),
                                );
                                ui.end_row();
                            }
                        })
                    });
                })
            });
        },
    );
    if let Some(c) = start {
        app.ui.dialog = None;
        app.start(c);
    }
}

/// Blocks window listing named (non-anonymous) blocks; clicking one starts INSERT with that block name already supplied.
fn blocks(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) {
    let mut pick = None;
    egui::Window::new(crate::tl!("Blocks")).id(egui::Id::unique("Blocks")).open(open).default_size(vec2(320.0, 360.0)).show(ctx, |ui| {
        crate::rtl::body(ui, |ui| {
            let Ok(d) = app.session.doc() else { return };
            let names: Vec<&String> = d.blocks.keys().filter(|k| !k.starts_with('*')).collect();
            if names.is_empty() {
                ui.label(crate::tl!("No blocks defined in this drawing."));
            }
            for n in names {
                if ui.button(n).on_hover_text(crate::tl!("Insert this block")).clicked() {
                    pick = Some(n.clone());
                }
            }
        })
    });
    if let Some(n) = pick {
        insert_block(app, &n);
    }
}

/// Start INSERT with `name` already given at its block name prompt, so the next prompt asks for
/// the insertion point.
fn insert_block(app: &mut CadApp, name: &str) {
    app.start("insert");
    if app.session.running.as_ref().is_none_or(|r| r.id != "insert") {
        return;
    }
    if let Err(e) = app.session.input(draftcraft_engine::Input::Text(name.to_string())) {
        app.session.echo(e.to_string());
    }
}

/// Interface Language combo; selecting a language runs `ui.language` with its code.
fn language(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) {
    egui::Window::new(crate::tl!("Interface Language")).id(egui::Id::unique("interface_language")).open(open).resizable(false).show(ctx, |ui| {
        crate::rtl::body(ui, |ui| {
            craft_ui::ComboBox::from_id_salt("interface_language_choice").selected_text(app.ui.interface_language.name()).show_ui(ui, |ui| {
                for preference in crate::i18n::Preference::for_picker() {
                    if ui.selectable_label(app.ui.interface_language == preference, preference.name()).clicked() {
                        let _ = app.run("ui.language", serde_json::json!({"lang": preference.code()}));
                        ui.ctx().request_repaint();
                    }
                }
            });
            fallback_choice(app, ui);
        })
    });
}

/// For a close-call language ([`crate::i18n::close_call`]): which language its missing strings
/// show in. Unanswered, it asks (English meanwhile); answered, it stays here to be changed.
fn fallback_choice(app: &mut CadApp, ui: &mut egui::Ui) {
    let code = app.language();
    let Some(related) = crate::i18n::close_call(code) else { return };
    let Some(related_pref) = crate::i18n::Preference::parse(related) else { return };
    let chosen = app.ui.interface_fallback.get(code).cloned();
    ui.add_space(6.0);
    if chosen.is_none() {
        let name = crate::i18n::Preference::parse(code).map_or(code.to_string(), |p| p.name().to_string());
        ui.label(egui::RichText::new(crate::tf!("Some phrases aren't translated into {language} yet. Show them in:", language = name)).strong());
    } else {
        ui.label(crate::tl!("When a phrase isn't translated, show it in:"));
    }
    ui.horizontal(|ui| {
        for (choice, label) in [(related, related_pref.name()), ("en", "English")] {
            if ui.selectable_label(chosen.as_deref() == Some(choice), label).clicked() {
                // The preference as it is (Auto stays Auto), with the answer for the shown language.
                let lang = app.ui.interface_language.code();
                let _ = app.run("ui.language", serde_json::json!({"lang": lang, "fallback": choice}));
                ui.ctx().request_repaint();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use draftcraft_engine::doc::EntityKind;
    use draftcraft_engine::geom::Vec2;
    use draftcraft_engine::{Input, Session};
    use serde_json::json;

    use crate::{CadApp, Services};

    #[test]
    fn fractional_length_precisions_list_binary_fractions() {
        let labels = ["1\"", "1/2\"", "1/4\"", "1/8\"", "1/16\"", "1/32\"", "1/64\"", "1/128\"", "1/256\""];
        let want: Vec<(i64, String)> = labels.iter().enumerate().map(|(k, l)| (k as i64, l.to_string())).collect();
        assert_eq!(super::length_precisions(4), want);
        assert_eq!(super::length_precisions(5), want);
        assert_eq!(super::length_precisions(2).len(), 9);
    }

    #[test]
    fn picking_a_block_starts_insert_with_its_name() {
        let mut app = CadApp::new(Session::new(), Services::default());
        let c = app.session.execute("circle", &json!({"center": [0, 0], "radius": 1})).unwrap();
        let h = c["handle"].as_str().unwrap().to_string();
        app.session.execute("block", &json!({"name": "Door 2", "base": [0, 0], "handles": [h], "keep": "delete"})).unwrap();
        // A command already running is replaced, as when a command is typed.
        app.start("line");

        super::insert_block(&mut app, "Door 2");
        assert!(app.session.running.as_ref().is_some_and(|r| r.id == "insert"));
        assert_eq!(app.session.current_prompt().map(|p| p.message), Some("Specify insertion point".to_string()));

        app.session.input(Input::Point(Vec2::new(5.0, 6.0))).unwrap();
        // X scale, Y scale and rotation take their defaults.
        for _ in 0..3 {
            app.session.input(Input::Enter).unwrap();
        }
        assert!(app.session.running.is_none());
        let d = app.session.doc().unwrap();
        let mut ins = Vec::new();
        for e in d.model.iter() {
            if let EntityKind::Insert(i) = &e.kind {
                ins.push(i.clone());
            }
        }
        assert_eq!(ins.len(), 1);
        assert_eq!(ins[0].block, "Door 2");
        assert!((ins[0].insert.x - 5.0).abs() < 1e-9 && (ins[0].insert.y - 6.0).abs() < 1e-9);
    }

    #[test]
    fn picking_a_missing_block_keeps_asking_for_a_name() {
        let mut app = CadApp::new(Session::new(), Services::default());
        super::insert_block(&mut app, "Nope");
        assert!(app.session.running.as_ref().is_some_and(|r| r.id == "insert"));
        assert_eq!(app.session.current_prompt().map(|p| p.message), Some("Enter block name".to_string()));
    }

    fn frame(app: &mut CadApp, ctx: &egui::Context) {
        let mut out = ctx.run_ui(Default::default(), |ui| super::show(app, ui.ctx()));
        out.textures_delta.clear();
    }

    /// The Dimension Style dialog's "..." beside Text style opens the Text Style dialog, and
    /// closing that one shows the Dimension Style dialog again; any other dialog drops the way
    /// back.
    #[test]
    fn the_text_style_dialog_opened_from_dimension_style_goes_back_to_it() {
        let mut app = CadApp::new(Session::new(), Services::default());
        let ctx = egui::Context::default();
        app.ui.dialog = Some("dimstyle".into());
        frame(&mut app, &ctx);
        assert_eq!(app.ui.dialog.as_deref(), Some("dimstyle"));
        ctx.data_mut(|d| d.insert_temp(egui::Id::unique(crate::managers::OPEN_TEXT_STYLE), true));
        frame(&mut app, &ctx);
        assert_eq!(app.ui.dialog.as_deref(), Some("textstyle"));
        frame(&mut app, &ctx);
        assert_eq!(app.ui.dialog.as_deref(), Some("textstyle"), "the Text Style dialog stays open");
        super::closed(&mut app, "textstyle");
        assert_eq!(app.ui.dialog.as_deref(), Some("dimstyle"));
        assert!(app.ui.dialog_return.is_none());
        // Opened on its own, it closes to nothing.
        app.ui.dialog = Some("textstyle".into());
        super::closed(&mut app, "textstyle");
        assert_eq!(app.ui.dialog, None);
        // Another dialog in its place drops the way back.
        app.ui.dialog = Some("linetype".into());
        app.ui.dialog_return = Some(("textstyle".into(), "dimstyle".into()));
        frame(&mut app, &ctx);
        assert!(app.ui.dialog_return.is_none());
    }

    /// Every tab of the Dimension Style dialog draws, with its preview, in a metric and an
    /// imperial drawing, for styles in every unit format.
    #[test]
    fn every_dimension_style_tab_draws() {
        for metric in [false, true] {
            let mut app = CadApp::new(Session::new(), Services::default());
            app.session.execute("setvar", &json!({ "name": "INSUNITS", "value": if metric { 4 } else { 1 } })).unwrap();
            app.session.execute("style", &json!({ "name": "Fixed", "height": 0.25 })).unwrap();
            for (unit, preset) in
                [(1, "decimal-inches"), (3, "feet-decimal-inches"), (4, "architectural"), (5, "fractional-inches"), (2, "millimeters")]
            {
                app.session
                    .execute("dimstyle", &json!({ "name": "Standard", "unitsPreset": preset, "DIMLUNIT": unit, "textStyle": "Fixed", "DIMTOL": 1 }))
                    .unwrap();
                let ctx = egui::Context::default();
                app.ui.dialog = Some("dimstyle".into());
                for tab in 0..9_usize {
                    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("dimstyle_tab"), tab));
                    frame(&mut app, &ctx);
                    assert_eq!(app.ui.dialog.as_deref(), Some("dimstyle"), "tab {tab}");
                }
            }
        }
    }
}
