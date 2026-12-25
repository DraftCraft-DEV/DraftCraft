//! Contextual ribbon tabs: a tab of its own appears after the others, in the accent colour, while
//! its context holds, and is selected when the context begins, as on Windows: Hatch Creation while
//! HATCH or GRADIENT is running, Text Editor while MTEXT's editor is open, Block Editor in the
//! Block Editor, and Hatch Editor, Array, Image or PDF Underlay while the selection is only
//! hatches, one associative array, raster images or PDF underlays. When the context ends the
//! ribbon goes back to the tab it was on.
//!
//! The Text Editor tab's buttons are UI commands (`ui.mtext.*`) the editor applies to its
//! selection on the next frame ([`crate::mtext_editor`]); Hatch Creation's buttons are
//! `ui.hatch.*`; the other tabs start ordinary commands.

use draftcraft_engine::doc::EntityKind;
use serde_json::Value;

use super::Col::{Icons, Large, Small, Text};
use super::{RibbonPanel, RibbonTab, TextCol, b, d};
use crate::CadApp;
use crate::icons::Icon;
use crate::presets::{ATTACH_MORE, COLUMNS_MORE, LIST_MORE, SPACING_MORE, SYMBOL_MORE};

pub(crate) const TEXT_EDITOR: &str = "Text Editor";
pub(crate) const BLOCK_EDITOR: &str = "Block Editor";
pub(crate) const HATCH_CREATION: &str = "Hatch Creation";
pub(crate) const HATCH_EDITOR: &str = "Hatch Editor";
pub(crate) const ARRAY: &str = "Array";
pub(crate) const IMAGE: &str = "Image";
pub(crate) const PDF_UNDERLAY: &str = "PDF Underlay";
/// Shown while a layout (paper space) is current and nothing else calls for a tab.
pub(crate) const LAYOUT: &str = "Layout";

/// Close button of the tabs that a selection opens: it clears the selection.
const CLOSE_SELECTION: super::Btn = b(Icon::CloseTab, "ui.context.close", "Close");

pub(crate) const CONTEXT_TABS: &[RibbonTab] = &[
    RibbonTab {
        name: HATCH_CREATION,
        panels: &[
            RibbonPanel {
                title: "Boundaries",
                cols: &[Small(&[
                    b(Icon::Hatch, "ui.hatch.pick", "Pick Points"),
                    b(Icon::SelectObjects, "ui.hatch.select", "Select"),
                    b(Icon::Boundary, "ui.hatch.remove", "Remove"),
                ])],
            },
            RibbonPanel { title: "Pattern", cols: &[Large(b(Icon::Hatch, "ui.hatch.library", "Hatch Library"))] },
            RibbonPanel { title: "Properties", cols: &[Small(&[b(Icon::Properties, "ui.hatch.dialog", "Hatch and Gradient dialog…")])] },
            RibbonPanel { title: "Origin", cols: &[Large(b(Icon::Hatch, "ui.hatch.origin", "Origin"))] },
            RibbonPanel {
                title: "Options",
                cols: &[Small(&[b(Icon::MatchProp, "ui.hatch.match", "Match Properties"), b(Icon::Properties, "ui.hatch.annotative", "Annotative")])],
            },
            RibbonPanel { title: "Close", cols: &[Large(b(Icon::CloseTab, "ui.hatch.close", "Close Hatch Creation"))] },
        ],
    },
    RibbonTab {
        name: TEXT_EDITOR,
        panels: &[
            RibbonPanel {
                title: "Style",
                cols: &[
                    Text(TextCol::Style),
                    Small(&[b(Icon::Annotation, "ui.mtext.annotative", "Annotative"), b(Icon::BackgroundMask, "ui.mtext.mask", "Mask")]),
                ],
            },
            RibbonPanel {
                title: "Formatting",
                cols: &[
                    Small(&[b(Icon::Bold, "ui.mtext.bold", "Bold"), b(Icon::Italic, "ui.mtext.italic", "Italic")]),
                    Small(&[b(Icon::Underline, "ui.mtext.underline", "Underline"), b(Icon::Overline, "ui.mtext.overline", "Overline")]),
                    Text(TextCol::Font),
                ],
            },
            RibbonPanel {
                title: "Paragraph",
                cols: &[
                    Large(d(Icon::Justification, "ui.mtext.justification", "Justification", ATTACH_MORE)),
                    Small(&[
                        d(Icon::Bullets, "ui.mtext.lists", "Bullets and Numbering", LIST_MORE),
                        d(Icon::LineSpacing, "ui.mtext.linespacing", "Line Spacing", SPACING_MORE),
                        b(Icon::ParagraphDialog, "ui.mtext.paragraph", "Paragraph…"),
                    ]),
                    Icons(&[
                        b(Icon::AlignLeft, "ui.mtext.left", "Left"),
                        b(Icon::AlignCenter, "ui.mtext.center", "Center"),
                        b(Icon::AlignRight, "ui.mtext.right", "Right"),
                    ]),
                    Icons(&[b(Icon::AlignJustify, "ui.mtext.justify", "Justify"), b(Icon::AlignDistribute, "ui.mtext.distribute", "Distribute")]),
                ],
            },
            RibbonPanel {
                title: "Insert",
                cols: &[
                    Large(d(Icon::TextColumns, "ui.mtext.columns", "Columns", COLUMNS_MORE)),
                    Large(d(Icon::Symbol, "ui.mtext.symbol", "Symbol", SYMBOL_MORE)),
                    Large(b(Icon::Field, "ui.mtext.field", "Field")),
                ],
            },
            RibbonPanel { title: "Close", cols: &[Large(b(Icon::CloseTab, "ui.mtext.ok", "Close Text Editor"))] },
        ],
    },
    RibbonTab {
        name: BLOCK_EDITOR,
        panels: &[
            RibbonPanel {
                title: "Open/Save",
                cols: &[
                    Large(b(Icon::BlockEdit, "bedit", "Edit Block")),
                    Small(&[b(Icon::Save, "bsave", "Save Block"), b(Icon::SaveAs, "bsaveas", "Save Block As")]),
                ],
            },
            RibbonPanel { title: "Geometry", cols: &[Large(b(Icon::Constraint, "autoconstrain", "Auto Constrain"))] },
            RibbonPanel {
                title: "Action Parameters",
                cols: &[
                    Large(b(Icon::Parameters, "bparameter", "Parameter")),
                    Small(&[b(Icon::DimLinear, "ui.bedit.linear", "Linear"), b(Icon::Point, "ui.bedit.point", "Point")]),
                    Large(b(Icon::Stretch, "baction", "Action")),
                    Small(&[b(Icon::Move, "ui.bedit.move", "Move"), b(Icon::Stretch, "ui.bedit.stretch", "Stretch")]),
                ],
            },
            RibbonPanel {
                title: "Manage",
                cols: &[
                    Large(b(Icon::AttDef, "attdef", "Attribute Definition")),
                    Small(&[b(Icon::List, "battman", "Manage Attributes"), b(Icon::Redo, "attsync", "Synchronize")]),
                ],
            },
            RibbonPanel { title: "Close", cols: &[Large(b(Icon::CloseTab, "bclose", "Close Block Editor"))] },
        ],
    },
    RibbonTab {
        name: HATCH_EDITOR,
        panels: &[
            RibbonPanel { title: "Pattern", cols: &[Large(b(Icon::Hatch, "hatchedit", "Hatch Edit"))] },
            RibbonPanel {
                title: "Properties",
                cols: &[Small(&[b(Icon::Properties, "properties", "Properties"), b(Icon::MatchProp, "matchprop", "Match Properties")])],
            },
            RibbonPanel {
                title: "Options",
                cols: &[Small(&[b(Icon::MoveBottom, "hatchtoback", "Send Hatches to Back"), b(Icon::Boundary, "boundary", "Boundary")])],
            },
            RibbonPanel { title: "Close", cols: &[Large(CLOSE_SELECTION)] },
        ],
    },
    RibbonTab {
        name: ARRAY,
        panels: &[
            RibbonPanel {
                title: "Options",
                cols: &[Large(b(Icon::ArrayRect, "arrayedit", "Edit Array")), Small(&[b(Icon::Explode, "explode", "Explode")])],
            },
            RibbonPanel { title: "Properties", cols: &[Small(&[b(Icon::Properties, "properties", "Properties")])] },
            RibbonPanel { title: "Close", cols: &[Large(CLOSE_SELECTION)] },
        ],
    },
    RibbonTab {
        name: IMAGE,
        panels: &[
            RibbonPanel { title: "Adjust", cols: &[Large(b(Icon::Adjust, "imageadjust", "Adjust"))] },
            RibbonPanel { title: "Clipping", cols: &[Large(b(Icon::ClipFrame, "imageclip", "Create Clipping Boundary"))] },
            RibbonPanel {
                title: "Options",
                cols: &[Small(&[b(Icon::List, "image", "External References"), b(Icon::MoveBottom, "draworder", "Draw Order")])],
            },
            RibbonPanel { title: "Close", cols: &[Large(CLOSE_SELECTION)] },
        ],
    },
    RibbonTab {
        name: PDF_UNDERLAY,
        panels: &[
            RibbonPanel { title: "Adjust", cols: &[Large(b(Icon::Adjust, "pdfadjust", "Adjust"))] },
            RibbonPanel { title: "Clipping", cols: &[Large(b(Icon::ClipFrame, "pdfclip", "Create Clipping Boundary"))] },
            RibbonPanel {
                title: "Options",
                cols: &[Large(b(Icon::Pdf, "pdfimport", "PDF Import")), Small(&[b(Icon::List, "ulayers", "Underlay Layers")])],
            },
            RibbonPanel { title: "Close", cols: &[Large(CLOSE_SELECTION)] },
        ],
    },
    RibbonTab {
        name: LAYOUT,
        panels: &[
            RibbonPanel {
                title: "Layout",
                cols: &[Large(b(Icon::NewLayout, "layout.new", "New")), Large(b(Icon::PageSetup, "pagesetup", "Page Setup"))],
            },
            RibbonPanel {
                title: "Layout Viewports",
                cols: &[
                    Large(b(Icon::Viewport, "mview", "Rectangular")),
                    Small(&[
                        b(Icon::Polygon, "mview.polygonal", "Polygonal"),
                        b(Icon::ClipFrame, "vpclip", "Clip"),
                        b(Icon::Lock, "ui.layout.lock", "Lock"),
                    ]),
                    Large(b(Icon::InsertView, "view", "Named Views")),
                ],
            },
            RibbonPanel {
                title: "Viewport",
                cols: &[Small(&[b(Icon::Layers, "vplayer", "Viewport Layer Freeze"), b(Icon::Properties, "properties", "Properties")])],
            },
            RibbonPanel { title: "Plot", cols: &[Large(b(Icon::Plot, "plot", "Plot")), Small(&[b(Icon::Pdf, "exportpdf", "Export to PDF")])] },
        ],
    },
];

/// Which contextual tab is up and the tab the ribbon was on before it.
#[derive(Default)]
pub struct State {
    shown: Option<&'static str>,
    before: Option<String>,
    /// A Text Editor tab button (and its parameters: a style, height, font or colour picked from
    /// a list) for the MTEXT editor to apply on its next frame.
    pub(crate) text_action: Option<(&'static str, Value)>,
    /// What the open text editor shows, for the Text Editor tab's lists and lit buttons.
    pub(crate) text_view: Option<crate::mtext_editor::View>,
}

fn tab(name: &str) -> Option<&'static RibbonTab> {
    CONTEXT_TABS.iter().find(|t| t.name == name)
}

pub(crate) fn is_contextual(name: &str) -> bool {
    tab(name).is_some()
}

/// The contextual tab the app's state calls for now.
pub(crate) fn current(app: &CadApp) -> Option<&'static RibbonTab> {
    if crate::hatchbar::shown(app) {
        return tab(HATCH_CREATION);
    }
    if crate::mtext_editor::is_open(app) {
        return tab(TEXT_EDITOR);
    }
    let st = app.session.state().ok()?;
    if st.block_editor().is_some() {
        return tab(BLOCK_EDITOR);
    }
    let d = &st.doc;
    let kinds: Vec<&'static str> = st
        .selection
        .iter()
        .take(10_000)
        .map(|h| match d.entity(*h) {
            Some(e) if d.array_params(e).is_some() => ARRAY,
            Some(e) => match &e.kind {
                EntityKind::Hatch(_) => HATCH_EDITOR,
                EntityKind::Image(i) if i.underlay.is_some() => PDF_UNDERLAY,
                EntityKind::Image(_) => IMAGE,
                _ => "",
            },
            None => "",
        })
        .collect();
    // A layout's own tab while a layout is current (not in a viewport's model space, where the
    // model is being worked on). It stays while objects without a tab of their own are selected,
    // so selecting and deselecting in a layout does not switch the ribbon back and forth.
    let layout = if st.space.layout().is_some() && st.mspace.is_none() { tab(LAYOUT) } else { None };
    let Some(&first) = kinds.first() else {
        return layout;
    };
    // One array at a time (its tab edits one); the other kinds may be many of the same.
    let same = kinds.iter().all(|k| *k == first) && (first != ARRAY || kinds.len() == 1);
    if first.is_empty() || !same {
        return layout;
    }
    tab(first)
}

/// Bring the ribbon to the contextual tab when a context begins and back when it ends.
pub(crate) fn update(app: &mut CadApp) {
    let now = current(app).map(|t| t.name);
    if now == app.ribbon_context.shown {
        return;
    }
    match now {
        Some(name) => {
            if app.ribbon_context.shown.is_none() || !is_contextual(&app.ui.ribbon_tab) {
                app.ribbon_context.before = Some(app.ui.ribbon_tab.clone());
            }
            app.ui.ribbon_tab = name.to_string();
        }
        None => {
            if let Some(before) = app.ribbon_context.before.take()
                && is_contextual(&app.ui.ribbon_tab)
            {
                app.ui.ribbon_tab = before;
            }
        }
    }
    app.ribbon_context.shown = now;
}

/// The Text Editor buttons and the Close button of the selection tabs.
pub(crate) fn route(app: &mut CadApp, id: &str, params: &Value) -> Option<Result<Value, String>> {
    if id == "ui.context.close" {
        app.session.set_selection(Vec::new());
        return Some(Ok(Value::Null));
    }
    if let Some(action) = id.strip_prefix("ui.hatch.") {
        if !crate::hatchbar::shown(app) {
            return Some(Err("Hatch Creation is not open.".into()));
        }
        use crate::hatchbar::Action;
        let a = match action {
            "pick" => Action::Mode(false),
            "select" => Action::Mode(true),
            "remove" => Action::Remove,
            "match" => Action::MatchProp,
            "close" => Action::Done,
            "cancel" => Action::Cancel,
            "dialog" | "library" => Action::Dialog,
            "annotative" => {
                let on = crate::hatchbar::values(app).annotative;
                Action::Set("HPANNOTATIVE", serde_json::json!(i64::from(!on)))
            }
            "origin" => {
                if let Err(e) = app.session.input(draftcraft_engine::Input::Keyword("Origin".into())) {
                    app.session.echo(e.to_string());
                }
                return Some(Ok(Value::Null));
            }
            _ => return Some(Err(format!("Unknown Hatch Creation action {action}."))),
        };
        crate::hatchbar::apply(app, a);
        return Some(Ok(Value::Null));
    }
    // The Layout tab's Lock: MVIEW's Lock option, which then asks On or Off and the viewports.
    if id == "ui.layout.lock" {
        if let Err(e) = app.session.start("mview").and_then(|_| app.session.input(draftcraft_engine::Input::Keyword("Lock".into()))) {
            return Some(Err(e.to_string()));
        }
        return Some(Ok(Value::Null));
    }
    // The Block Editor tab's parameter and action buttons: BPARAMETER or BACTION with that type.
    let typed = match id {
        "ui.bedit.linear" => Some(("bparameter", "Linear")),
        "ui.bedit.point" => Some(("bparameter", "Point")),
        "ui.bedit.move" => Some(("baction", "Move")),
        "ui.bedit.stretch" => Some(("baction", "Stretch")),
        _ => None,
    };
    if let Some((cmd, kind)) = typed {
        if let Err(e) = app.session.start(cmd).and_then(|_| app.session.input(draftcraft_engine::Input::Keyword(kind.into()))) {
            return Some(Err(e.to_string()));
        }
        return Some(Ok(Value::Null));
    }
    let action = id.strip_prefix("ui.mtext.")?;
    let known = crate::mtext_editor::ACTIONS.iter().find(|a| **a == action)?;
    if !crate::mtext_editor::is_open(app) {
        return Some(Err("The text editor is not open.".into()));
    }
    app.ribbon_context.text_action = Some((known, params.clone()));
    Some(Ok(Value::Null))
}

#[cfg(test)]
mod tests {
    use draftcraft_engine::Session;
    use draftcraft_engine::doc::{EntityKind, Image, Underlay};
    use egui::{Rect, pos2, vec2};
    use serde_json::json;

    use super::*;
    use crate::Services;

    fn image(app: &mut CadApp, underlay: bool) -> draftcraft_engine::doc::Handle {
        let i = Image { underlay: underlay.then(|| Underlay { page: "1".into(), ..Default::default() }), ..Image::default() };
        app.session.add_entity(EntityKind::Image(i)).unwrap()
    }

    #[test]
    fn a_selection_brings_its_tab_and_clearing_it_goes_back() {
        let mut app = CadApp::new(Session::new(), Services::default());
        app.ui.ribbon_tab = "Insert".into();
        let (img, pdf) = (image(&mut app, false), image(&mut app, true));
        update(&mut app);
        assert_eq!(app.ui.ribbon_tab, "Insert");
        app.session.set_selection(vec![img]);
        update(&mut app);
        assert_eq!(app.ui.ribbon_tab, IMAGE);
        // From one contextual tab to another, the tab to go back to stays the first one.
        app.session.set_selection(vec![pdf]);
        update(&mut app);
        assert_eq!(app.ui.ribbon_tab, PDF_UNDERLAY);
        // A mixed selection has no contextual tab.
        app.session.set_selection(vec![img, pdf]);
        update(&mut app);
        assert_eq!(app.ui.ribbon_tab, "Insert");
        app.session.set_selection(vec![pdf]);
        update(&mut app);
        app.start("ui.context.close");
        assert!(app.session.selection().is_empty());
        update(&mut app);
        assert_eq!(app.ui.ribbon_tab, "Insert");
        // A tab the user picked meanwhile is kept when the context ends.
        app.session.set_selection(vec![img]);
        update(&mut app);
        app.ui.ribbon_tab = "View".into();
        app.session.set_selection(Vec::new());
        update(&mut app);
        assert_eq!(app.ui.ribbon_tab, "View");
    }

    #[test]
    fn a_layout_brings_the_layout_tab() {
        let mut app = CadApp::new(Session::new(), Services::default());
        assert!(current(&app).is_none(), "model space has no contextual tab");
        let name = app.session.doc().unwrap().layouts.iter().find(|l| l.name != "Model").map(|l| l.name.clone()).unwrap();
        app.session.execute("layout.set", &json!({ "name": name })).unwrap();
        assert_eq!(current(&app).map(|t| t.name), Some(LAYOUT));
        // A selection's own tab comes first.
        let img = image(&mut app, false);
        app.session.set_selection(vec![img]);
        assert_eq!(current(&app).map(|t| t.name), Some(IMAGE));
        app.session.set_selection(Vec::new());
        // Objects with no tab of their own keep the Layout tab, so the ribbon does not jump to
        // another tab on every select and back on every deselect.
        let line = app.session.execute("line", &json!({ "points": [[0, 0], [10, 0]] })).unwrap();
        let line = line.get("handle").or_else(|| line.get("handles").and_then(|a| a.get(0))).and_then(|h| h.as_str()).unwrap();
        let line = draftcraft_doc::Handle::parse_hex(line).unwrap();
        update(&mut app);
        app.ui.ribbon_tab = "Home".into();
        app.session.set_selection(vec![line]);
        assert_eq!(current(&app).map(|t| t.name), Some(LAYOUT));
        update(&mut app);
        assert_eq!(app.ui.ribbon_tab, "Home", "a click on Home is kept while selecting a line");
        app.session.set_selection(Vec::new());
        update(&mut app);
        assert_eq!(app.ui.ribbon_tab, "Home", "and while deselecting it");
        // The Lock button starts MVIEW's Lock option.
        app.start("ui.layout.lock");
        assert_eq!(app.session.running.as_ref().map(|r| r.id.as_str()), Some("mview"));
    }

    #[test]
    fn the_block_editor_buttons_start_a_parameter_or_action_of_their_kind() {
        let mut app = CadApp::new(Session::new(), Services::default());
        // Outside the Block Editor BPARAMETER is refused, and the button says so.
        assert!(route(&mut app, "ui.bedit.linear", &Value::Null).is_some_and(|r| r.is_err()));
        let blocks = tab(BLOCK_EDITOR).unwrap();
        let ids: Vec<&str> = blocks
            .panels
            .iter()
            .flat_map(|p| p.cols.iter())
            .flat_map(|c| match c {
                crate::ribbon::Col::Large(b) => std::slice::from_ref(b),
                crate::ribbon::Col::Small(bs) | crate::ribbon::Col::Icons(bs) => bs,
                _ => &[],
            })
            .map(|b| b.cmd)
            .collect();
        for id in ["ui.bedit.linear", "ui.bedit.point", "ui.bedit.move", "ui.bedit.stretch", "attdef", "battman", "attsync"] {
            assert!(ids.contains(&id), "{id} is on the Block Editor tab");
        }
    }

    #[test]
    fn the_text_editor_tab_formats_the_editor_text() {
        let ctx = egui::Context::default();
        let mut app = CadApp::new(Session::new(), Services::default());
        let frame = |app: &mut CadApp| {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 800.0))), ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| crate::mtext_editor::show(app, ui.ctx()));
            out.textures_delta.clear();
        };
        assert!(app.run("ui.mtext.bold", json!(null)).is_err(), "no editor open");
        app.start("mtext");
        app.session.input(draftcraft_engine::Input::Point(draftcraft_geom::Vec2::new(1.0, 1.0))).unwrap();
        app.session.input(draftcraft_engine::Input::Point(draftcraft_geom::Vec2::new(6.0, 0.0))).unwrap();
        frame(&mut app);
        update(&mut app);
        assert_eq!(app.ui.ribbon_tab, TEXT_EDITOR);
        // Bold, then the degree sign typed in bold, then Close Text Editor.
        app.start("ui.mtext.bold");
        frame(&mut app);
        app.start("ui.mtext.degree");
        frame(&mut app);
        app.start("ui.mtext.ok");
        frame(&mut app);
        let d = app.session.doc().unwrap();
        let text = d.model.iter().find_map(|e| if let EntityKind::MText(m) = &e.kind { Some(m.contents.clone()) } else { None });
        let text = text.expect("the MTEXT was made");
        assert!(text.contains("|b1") && text.contains("°"), "{text}");
        update(&mut app);
        assert_ne!(app.ui.ribbon_tab, TEXT_EDITOR);
    }

    #[test]
    fn hatch_brings_the_creation_tab_and_close_goes_back() {
        use draftcraft_engine::doc::Drawing;
        let mut s = Session::new();
        s.open_drawing(Drawing::new_metric(), "Hatch", None);
        s.execute("rectang", &json!({ "p1": [0, 0], "p2": [10, 10] })).unwrap();
        let mut app = CadApp::new(s, Services::default());
        app.ui.ribbon_tab = "Home".into();
        update(&mut app);
        assert_eq!(app.ui.ribbon_tab, "Home");
        app.start("hatch");
        update(&mut app);
        assert_eq!(app.ui.ribbon_tab, HATCH_CREATION);
        assert!(crate::hatchbar::shown(&app));
        assert!(!crate::hatchbar::floating(&app), "the ribbon is on, so the window is not");
        app.start("ui.hatch.close");
        update(&mut app);
        assert!(app.session.running.is_none());
        assert_ne!(app.ui.ribbon_tab, HATCH_CREATION);
        assert_eq!(app.ui.ribbon_tab, "Home");
    }

    #[test]
    fn without_a_ribbon_hatch_keeps_the_floating_window() {
        use draftcraft_engine::doc::Drawing;
        let mut s = Session::new();
        s.open_drawing(Drawing::new_metric(), "Hatch", None);
        let mut app = CadApp::new(s, Services::default());
        app.ui.show_toolbar = false;
        app.start("hatch");
        update(&mut app);
        assert!(crate::hatchbar::shown(&app));
        assert!(crate::hatchbar::floating(&app));
        // No ribbon, so the tab is not forced on (the ribbon itself is hidden).
        assert!(current(&app).is_some_and(|t| t.name == HATCH_CREATION));
    }
}
