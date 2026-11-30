//! The Block Definition dialog (BLOCK typed or from a menu) and the Write Block dialog (WBLOCK),
//! as AutoCAD on Windows shows them: name, base point, objects and the block's behaviour in one
//! place, picked in the drawing with Pick point and Select objects. OK runs the BLOCK or WBLOCK
//! command's JSON form, so the dialog itself never changes the drawing. -BLOCK, -WBLOCK and JSON
//! calls keep the command line and the JSON form.

use draftcraft_doc::Handle;
use draftcraft_geom::Vec2;
use egui::vec2;
use serde_json::{Value, json};

use crate::CadApp;

/// What becomes of the selected objects once the block is defined.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Keep {
    Retain,
    #[default]
    Convert,
    Delete,
}

impl Keep {
    fn json(self) -> &'static str {
        match self {
            Keep::Retain => "retain",
            Keep::Convert => "convert",
            Keep::Delete => "delete",
        }
    }
}

/// What a pick in the drawing is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Picking {
    Base,
    Objects,
}

/// The Block Definition dialog's choices.
#[derive(Clone, Debug)]
pub struct BlockDlgState {
    pub name: String,
    pub base: Vec2,
    pub objects: Vec<Handle>,
    pub keep: Keep,
    pub annotative: bool,
    pub scale_uniformly: bool,
    pub explodable: bool,
    /// INSUNITS code of the block's insertion units.
    pub units: u8,
    pub hyperlink: String,
    pub description: String,
    pub open_editor: bool,
    /// Why the last OK failed.
    pub error: Option<String>,
    /// OK on a name a block already has: asking whether to redefine it.
    pub confirm_redefine: bool,
    picking: Option<Picking>,
    uid: u64,
}

impl Default for BlockDlgState {
    fn default() -> Self {
        BlockDlgState {
            name: String::new(),
            base: Vec2::ZERO,
            objects: Vec::new(),
            keep: Keep::Convert,
            annotative: false,
            scale_uniformly: false,
            explodable: true,
            units: 0,
            hyperlink: String::new(),
            description: String::new(),
            open_editor: false,
            error: None,
            confirm_redefine: false,
            picking: None,
            uid: 0,
        }
    }
}

/// What WBLOCK writes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Source {
    Block,
    Whole,
    #[default]
    Objects,
}

/// The Write Block dialog's choices.
#[derive(Clone, Debug, Default)]
pub struct WblockDlgState {
    pub source: Source,
    pub block: String,
    pub base: Vec2,
    pub objects: Vec<Handle>,
    /// Delete from drawing (else Retain).
    pub delete: bool,
    pub path: String,
    pub error: Option<String>,
    picking: Option<Picking>,
    uid: u64,
}

fn drawing_uid(app: &CadApp) -> u64 {
    app.session.state().map(|s| s.uid).unwrap_or_default()
}

/// The named blocks a user can pick (no anonymous blocks, layouts or external references).
fn block_names(app: &CadApp) -> Vec<String> {
    let Ok(d) = app.session.doc() else { return Vec::new() };
    let mut names: Vec<String> =
        d.blocks.values().filter(|b| !b.anonymous && !b.name.starts_with('*') && b.xref_path.is_none()).map(|b| b.name.clone()).collect();
    names.sort_by_key(|n| n.to_lowercase());
    names
}

fn block_exists(app: &CadApp, name: &str) -> bool {
    app.session.doc().is_ok_and(|d| d.blocks.keys().any(|k| k.eq_ignore_ascii_case(name.trim())))
}

/// Open the Block Definition dialog; objects already selected become its objects.
pub fn open_block(app: &mut CadApp) {
    let units = app.session.doc().map(|d| d.header.i64("INSUNITS", 0)).ok().and_then(|u| u8::try_from(u).ok()).filter(|u| *u <= 20).unwrap_or(0);
    let objects = app.session.selection();
    app.block_dlg = Some(BlockDlgState { units, objects, uid: drawing_uid(app), ..BlockDlgState::default() });
    app.ui.dialog = Some("block".into());
}

/// Where WBLOCK suggests writing: the drawing's folder, else the home folder.
fn suggested_path(app: &CadApp) -> String {
    let folder = app
        .session
        .state()
        .ok()
        .and_then(|s| s.path.clone())
        .and_then(|p| std::path::Path::new(&p).parent().map(std::path::Path::to_path_buf))
        .or_else(|| std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(std::path::PathBuf::from));
    match folder {
        Some(f) => f.join("new block.dwg").to_string_lossy().into_owned(),
        None => "new block.dwg".into(),
    }
}

/// Open the Write Block dialog; objects already selected become its objects.
pub fn open_wblock(app: &mut CadApp) {
    let objects = app.session.selection();
    let block = block_names(app).into_iter().next().unwrap_or_default();
    let path = suggested_path(app);
    app.wblock_dlg = Some(WblockDlgState { objects, block, path, uid: drawing_uid(app), ..WblockDlgState::default() });
    app.ui.dialog = Some("wblock".into());
}

/// Hide the dialog and pick in the drawing through DLGPICK.
fn start_pick(app: &mut CadApp, what: Picking) {
    app.session.dialog_pick = None;
    app.ui.dialog = None;
    app.session.set_selection(Vec::new());
    app.start("dlgpick");
    let kw = match what {
        Picking::Base => "Point",
        Picking::Objects => "Objects",
    };
    if app.session.running.is_some()
        && let Err(e) = app.session.input(draftcraft_engine::Input::Keyword(kw.into()))
    {
        app.session.echo(e.to_string());
    }
}

/// Every frame: once a pick has ended, take what was picked and bring the dialog back.
pub fn resume(app: &mut CadApp) {
    if app.session.running.is_some() {
        return;
    }
    if let Some(what) = app.block_dlg.as_ref().and_then(|s| s.picking) {
        let picked = app.session.dialog_pick.take();
        if let Some(st) = app.block_dlg.as_mut() {
            st.picking = None;
            take_pick(what, picked, &mut st.base, &mut st.objects);
        }
        app.ui.dialog = Some("block".into());
    }
    if let Some(what) = app.wblock_dlg.as_ref().and_then(|s| s.picking) {
        let picked = app.session.dialog_pick.take();
        if let Some(st) = app.wblock_dlg.as_mut() {
            st.picking = None;
            take_pick(what, picked, &mut st.base, &mut st.objects);
        }
        app.ui.dialog = Some("wblock".into());
    }
}

fn take_pick(what: Picking, picked: Option<draftcraft_engine::cmd::fieldcmd::DialogPick>, base: &mut Vec2, objects: &mut Vec<Handle>) {
    let Some(p) = picked else { return };
    match what {
        Picking::Base => {
            if let Some(q) = p.point.filter(|q| q.is_finite()) {
                *base = q;
            }
        }
        Picking::Objects => *objects = p.handles,
    }
}

/// BLOCK's JSON parameters for the dialog's choices.
pub fn block_params(st: &BlockDlgState) -> Value {
    let mut p = json!({
        "name": st.name.trim(),
        "base": [st.base.x, st.base.y],
        "handles": st.objects.iter().map(|h| h.hex()).collect::<Vec<_>>(),
        "keep": st.keep.json(),
        "annotative": st.annotative,
        "scaleUniformly": st.scale_uniformly,
        "explodable": st.explodable,
        "units": st.units,
    });
    let description = st.description.trim();
    if !description.is_empty() {
        p["description"] = json!(description);
    }
    let link = st.hyperlink.trim();
    if !link.is_empty() {
        p["hyperlink"] = json!(link);
    }
    p
}

/// WBLOCK's JSON parameters for the dialog's choices.
pub fn wblock_params(st: &WblockDlgState) -> Value {
    let path = st.path.trim();
    match st.source {
        Source::Block => json!({ "path": path, "name": st.block }),
        Source::Whole => json!({ "path": path, "whole": true }),
        Source::Objects => json!({
            "path": path,
            "handles": st.objects.iter().map(|h| h.hex()).collect::<Vec<_>>(),
            "base": [st.base.x, st.base.y],
            "keep": if st.delete { "delete" } else { "retain" },
        }),
    }
}

/// The base point section: Pick point and X/Y.
fn base_section(ui: &mut egui::Ui, base: &mut Vec2) -> bool {
    let mut pick = false;
    ui.label(egui::RichText::new(crate::tl!("Base point")).strong());
    pick |= ui.button(crate::tl!("Pick point")).clicked();
    for (axis, v) in [("X:", &mut base.x), ("Y:", &mut base.y)] {
        ui.horizontal(|ui| {
            ui.label(axis);
            ui.add(egui::DragValue::new(v).speed(0.0).max_decimals(6));
        });
    }
    pick
}

/// The objects section's Select objects button and count.
fn objects_line(ui: &mut egui::Ui, objects: &[Handle]) -> bool {
    let pick = ui.button(crate::tl!("Select objects")).clicked();
    let n = objects.len();
    // One template with the count in it, so each language words it and places the number its way.
    ui.label(if n == 0 { crate::tl!("No objects selected").to_string() } else { crate::tf!("Objects selected: {n}", n = n) });
    pick
}

fn buttons(ui: &mut egui::Ui, ok_label: &str, ready: bool) -> (bool, bool) {
    let (mut ok, mut cancel) = (false, false);
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        cancel |= ui.add(egui::Button::new(crate::tl!("Cancel")).min_size(vec2(80.0, 0.0))).clicked();
        ok |= ui.add_enabled(ready, egui::Button::new(ok_label).min_size(vec2(80.0, 0.0))).clicked();
    });
    (ok, cancel)
}

pub fn block_dialog(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) {
    if app.block_dlg.is_none() {
        open_block(app);
    }
    let here = app.session.state().map(|s| s.uid).ok();
    let Some(mut st) = app.block_dlg.take().filter(|s| Some(s.uid) == here) else {
        *open = false;
        return;
    };
    let names = block_names(app);
    let (mut pressed_ok, mut cancel, mut pick) = (false, false, None);
    egui::Window::new(crate::tl!("Block Definition")).id(egui::Id::unique("block_definition")).open(open).collapsible(false).resizable(false).show(
        ctx,
        |ui| {
            crate::rtl::body(ui, |ui| {
                ui.label(crate::tl!("Name:"));
                ui.horizontal(|ui| {
                    let r = ui.add(egui::TextEdit::singleline(&mut st.name).desired_width(380.0));
                    if r.changed() {
                        st.error = None;
                        st.confirm_redefine = false;
                    }
                    craft_ui::ComboBox::from_id_salt("block_names").selected_text("").width(24.0).show_ui(ui, |ui| {
                        for n in &names {
                            if ui.selectable_label(st.name.eq_ignore_ascii_case(n), n).clicked() {
                                st.name.clone_from(n);
                                st.error = None;
                                st.confirm_redefine = false;
                            }
                        }
                    });
                });
                ui.add_space(6.0);
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(130.0);
                        if base_section(ui, &mut st.base) {
                            pick = Some(Picking::Base);
                        }
                    });
                    ui.add_space(14.0);
                    ui.vertical(|ui| {
                        ui.set_width(140.0);
                        ui.label(egui::RichText::new(crate::tl!("Objects")).strong());
                        if objects_line(ui, &st.objects) {
                            pick = Some(Picking::Objects);
                        }
                        ui.radio_value(&mut st.keep, Keep::Retain, crate::tl!("Retain"));
                        ui.radio_value(&mut st.keep, Keep::Convert, crate::tl!("Convert to block"));
                        ui.radio_value(&mut st.keep, Keep::Delete, crate::tl!("Delete"));
                    });
                    ui.add_space(14.0);
                    ui.vertical(|ui| {
                        ui.set_width(150.0);
                        ui.label(egui::RichText::new(crate::tl!("Behavior")).strong());
                        ui.checkbox(&mut st.annotative, crate::tl!("Annotative"));
                        ui.checkbox(&mut st.scale_uniformly, crate::tl!("Scale uniformly"));
                        ui.checkbox(&mut st.explodable, crate::tl!("Allow exploding"));
                    });
                });
                ui.add_space(6.0);
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(200.0);
                        ui.label(egui::RichText::new(crate::tl!("Settings")).strong());
                        ui.label(crate::tl!("Block unit:"));
                        let shown = crate::dialogs::INSERTION_UNITS.get(usize::from(st.units)).copied().unwrap_or("Unitless");
                        craft_ui::ComboBox::from_id_salt("block_units").selected_text(crate::i18n::t(shown)).width(190.0).show_ui(ui, |ui| {
                            for (i, u) in crate::dialogs::INSERTION_UNITS.iter().enumerate().take(21) {
                                if let Ok(code) = u8::try_from(i) {
                                    ui.selectable_value(&mut st.units, code, crate::i18n::t(u));
                                }
                            }
                        });
                        ui.label(crate::tl!("Hyperlink:"));
                        ui.add(egui::TextEdit::singleline(&mut st.hyperlink).desired_width(190.0).hint_text("https://").char_limit(255));
                    });
                    ui.add_space(14.0);
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(crate::tl!("Description")).strong());
                        ui.add(egui::TextEdit::multiline(&mut st.description).desired_width(230.0).desired_rows(4).char_limit(255));
                    });
                });
                ui.add_space(6.0);
                ui.checkbox(&mut st.open_editor, crate::tl!("Open in block editor"));
                if let Some(e) = &st.error {
                    ui.colored_label(crate::theme::Tokens::get().warn, e);
                }
                if st.confirm_redefine {
                    ui.label(format!("{} \"{}\"", crate::tl!("A block with this name already exists. Redefine it?"), st.name.trim()));
                }
                ui.add_space(6.0);
                let ready = !st.name.trim().is_empty() && !st.objects.is_empty();
                let label = if st.confirm_redefine { crate::tl!("Redefine") } else { crate::tl!("OK") };
                let (o, c) = buttons(ui, label, ready);
                pressed_ok |= o;
                cancel |= c;
            })
        },
    );
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        cancel = true;
    }
    if let Some(what) = pick {
        st.picking = Some(what);
        app.block_dlg = Some(st);
        start_pick(app, what);
        return;
    }
    if pressed_ok {
        if !st.confirm_redefine && block_exists(app, &st.name) {
            st.confirm_redefine = true;
            app.block_dlg = Some(st);
            return;
        }
        match app.run("block", block_params(&st)) {
            Ok(_) => {
                *open = false;
                if st.open_editor
                    && let Err(e) = app.run("bedit", json!({ "name": st.name.trim() }))
                {
                    app.session.echo(e);
                }
            }
            Err(e) => {
                st.error = Some(e);
                st.confirm_redefine = false;
                app.block_dlg = Some(st);
            }
        }
        return;
    }
    if cancel {
        *open = false;
        return;
    }
    if *open {
        app.block_dlg = Some(st);
    }
}

pub fn wblock_dialog(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) {
    if app.wblock_dlg.is_none() {
        open_wblock(app);
    }
    let here = app.session.state().map(|s| s.uid).ok();
    let Some(mut st) = app.wblock_dlg.take().filter(|s| Some(s.uid) == here) else {
        *open = false;
        return;
    };
    let names = block_names(app);
    let (mut pressed_ok, mut cancel, mut pick, mut browse) = (false, false, None, false);
    egui::Window::new(crate::tl!("Write Block")).id(egui::Id::unique("write_block")).open(open).collapsible(false).resizable(false).show(ctx, |ui| {
        crate::rtl::body(ui, |ui| {
            ui.label(egui::RichText::new(crate::tl!("Source")).strong());
            ui.horizontal(|ui| {
                ui.add_enabled_ui(!names.is_empty(), |ui| ui.radio_value(&mut st.source, Source::Block, crate::tl!("Block:")));
                ui.add_enabled_ui(st.source == Source::Block, |ui| {
                    craft_ui::ComboBox::from_id_salt("wblock_block").selected_text(st.block.as_str()).width(220.0).show_ui(ui, |ui| {
                        for n in &names {
                            ui.selectable_value(&mut st.block, n.clone(), n);
                        }
                    });
                });
            });
            ui.radio_value(&mut st.source, Source::Whole, crate::tl!("Entire drawing"));
            ui.radio_value(&mut st.source, Source::Objects, crate::tl!("Objects"));
            ui.add_space(6.0);
            ui.add_enabled_ui(st.source == Source::Objects, |ui| {
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(150.0);
                        if base_section(ui, &mut st.base) {
                            pick = Some(Picking::Base);
                        }
                    });
                    ui.add_space(14.0);
                    ui.vertical(|ui| {
                        ui.set_width(180.0);
                        ui.label(egui::RichText::new(crate::tl!("Objects")).strong());
                        if objects_line(ui, &st.objects) {
                            pick = Some(Picking::Objects);
                        }
                        ui.radio_value(&mut st.delete, false, crate::tl!("Retain"));
                        ui.radio_value(&mut st.delete, true, crate::tl!("Delete from drawing"));
                    });
                });
            });
            ui.add_space(6.0);
            ui.label(egui::RichText::new(crate::tl!("Destination")).strong());
            ui.label(crate::tl!("File name and path:"));
            ui.horizontal(|ui| {
                if ui.add(egui::TextEdit::singleline(&mut st.path).desired_width(330.0)).changed() {
                    st.error = None;
                }
                browse |= ui.add_enabled(app.services.pick_save.is_some(), egui::Button::new("…")).clicked();
            });
            if let Some(e) = &st.error {
                ui.colored_label(crate::theme::Tokens::get().warn, e);
            }
            ui.add_space(6.0);
            let ready = !st.path.trim().is_empty()
                && match st.source {
                    Source::Block => !st.block.is_empty(),
                    Source::Whole => true,
                    Source::Objects => !st.objects.is_empty(),
                };
            let (o, c) = buttons(ui, crate::tl!("OK"), ready);
            pressed_ok |= o;
            cancel |= c;
        })
    });
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        cancel = true;
    }
    if browse {
        let name = std::path::Path::new(st.path.trim()).file_name().map_or_else(|| "new block.dwg".to_string(), |f| f.to_string_lossy().into_owned());
        if let Some(p) = app.services.pick_save.as_ref().and_then(|f| f(&name)) {
            st.path = p;
        }
    }
    if let Some(what) = pick {
        st.picking = Some(what);
        app.wblock_dlg = Some(st);
        start_pick(app, what);
        return;
    }
    if pressed_ok {
        match app.run("wblock", wblock_params(&st)) {
            Ok(r) => {
                *open = false;
                app.session.echo(crate::tf!("Written to {path}", path = r["path"].as_str().unwrap_or_default()));
            }
            Err(e) => {
                st.error = Some(e);
                app.wblock_dlg = Some(st);
            }
        }
        return;
    }
    if cancel {
        *open = false;
        return;
    }
    if *open {
        app.wblock_dlg = Some(st);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_params_carry_every_choice() {
        let st = BlockDlgState {
            name: " Door ".into(),
            base: Vec2::new(1.0, 2.0),
            objects: vec![Handle(0x2A)],
            keep: Keep::Retain,
            scale_uniformly: true,
            explodable: false,
            units: 4,
            hyperlink: "https://example.com".into(),
            ..BlockDlgState::default()
        };
        let p = block_params(&st);
        assert_eq!(p["name"], "Door");
        assert_eq!(p["base"], json!([1.0, 2.0]));
        assert_eq!(p["handles"], json!(["2A"]));
        assert_eq!(p["keep"], "retain");
        assert_eq!(p["scaleUniformly"], true);
        assert_eq!(p["explodable"], false);
        assert_eq!(p["units"], 4);
        assert_eq!(p["hyperlink"], "https://example.com");
        assert!(p.get("description").is_none());
    }

    #[test]
    fn the_block_params_define_a_block_in_the_engine() {
        let mut s = draftcraft_engine::Session::new();
        let c = s.execute("circle", &json!({"center": [0, 0], "radius": 1})).unwrap();
        let h = Handle::parse_hex(c["handle"].as_str().unwrap()).unwrap();
        let st = BlockDlgState { name: "Dot".into(), objects: vec![h], scale_uniformly: true, units: 4, ..BlockDlgState::default() };
        s.execute("block", &block_params(&st)).unwrap();
        let d = s.doc().unwrap();
        let b = d.block("Dot").unwrap();
        assert!(b.scale_uniformly && b.explodable);
        assert_eq!(b.units, 4);
    }

    #[test]
    fn wblock_params_follow_the_source() {
        let mut st = WblockDlgState { path: "/x/a.dwg".into(), block: "B".into(), objects: vec![Handle(0x10)], ..WblockDlgState::default() };
        assert_eq!(wblock_params(&st)["keep"], "retain");
        assert_eq!(wblock_params(&st)["handles"], json!(["10"]));
        st.delete = true;
        assert_eq!(wblock_params(&st)["keep"], "delete");
        st.source = Source::Whole;
        assert_eq!(wblock_params(&st), json!({"path": "/x/a.dwg", "whole": true}));
        st.source = Source::Block;
        assert_eq!(wblock_params(&st), json!({"path": "/x/a.dwg", "name": "B"}));
    }
}
