//! Torn-off ribbon panels in the desktop setup (egui viewports not embedded, as in the macOS,
//! Windows and X11 app, where other floating palettes open OS windows of their own): a torn-off
//! ribbon panel stays a window inside the main window, so the main window gets the whole title
//! bar drag. On macOS an OS window dragged by its title bar is moved by the window system's own
//! loop, in which the app gets no pointer events and draws nothing, so it could neither show the
//! drop band nor dock the panel; that is what a user saw. Every drag here is real pointer input:
//! press on the torn-off window's title bar, move in steps, release.

use std::{cell::RefCell, collections::HashMap, rc::Rc};

use craft_ui::docking::{DockArea, Hit};
use draftcraft_ui_egui::{CadApp, Services, docking::Panel};
use egui::{Event, Modifiers, PointerButton, Pos2, Rect, ViewportCommand, ViewportId, ViewportInfo, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

/// Where the main window's content sits on the desktop.
const ORIGIN: Pos2 = Pos2::new(0.0, 40.0);
const SCREEN: egui::Vec2 = egui::Vec2::new(1400.0, 900.0);

#[derive(Default)]
struct Os {
    windows: HashMap<ViewportId, Win>,
}

struct Win {
    /// Desktop rect of the content.
    rect: Rect,
    events: Vec<Event>,
}

impl Os {
    fn infos(&self) -> egui::ViewportIdMap<ViewportInfo> {
        let info = |rect: Rect| ViewportInfo {
            inner_rect: Some(rect),
            outer_rect: Some(rect),
            focused: Some(true),
            native_pixels_per_point: Some(1.0),
            monitor_size: Some(vec2(1600.0, 1000.0)),
            ..Default::default()
        };
        std::iter::once((ViewportId::ROOT, info(Rect::from_min_size(ORIGIN, SCREEN))))
            .chain(self.windows.iter().map(|(id, w)| (*id, info(w.rect))))
            .collect()
    }

    fn apply(&mut self, full: &egui::FullOutput) {
        for (id, out) in &full.viewport_output {
            let Some(w) = self.windows.get_mut(id) else { continue };
            for c in &out.commands {
                match c {
                    ViewportCommand::OuterPosition(p) => w.rect = Rect::from_min_size(*p, w.rect.size()),
                    ViewportCommand::InnerSize(s) => w.rect = Rect::from_min_size(w.rect.min, *s),
                    _ => {}
                }
            }
        }
    }
}

struct Desktop {
    h: Harness<'static, CadApp>,
    os: Rc<RefCell<Os>>,
    time: f64,
}

fn area_id() -> egui::Id {
    egui::Id::unique("draftcraft-docking")
}

fn press(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }
}

impl Desktop {
    fn new() -> Self {
        let mut s = draftcraft_engine::Session::new();
        s.open_drawing(draftcraft_engine::doc::Drawing::new_metric(), "970-base", None);
        let mut app = CadApp::new(s, Services::default());
        app.ui.in_window_menu = false;
        let os = Rc::new(RefCell::new(Os::default()));
        let shared = os.clone();
        egui::Context::set_immediate_viewport_renderer(move |ctx, mut viewport| {
            let id = viewport.ids.this;
            let input = {
                let mut os = shared.borrow_mut();
                let b = &viewport.builder;
                let rect = Rect::from_min_size(b.position.unwrap_or_default(), b.inner_size.unwrap_or(vec2(300.0, 200.0)));
                os.windows.entry(id).or_insert(Win { rect, events: Vec::new() });
                let viewports = os.infos();
                let w = os.windows.get_mut(&id).unwrap();
                egui::RawInput {
                    viewport_id: id,
                    viewports,
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, w.rect.size())),
                    events: std::mem::take(&mut w.events),
                    focused: true,
                    ..Default::default()
                }
            };
            let mut full = ctx.run_ui(input, |ui| (viewport.viewport_ui_cb)(ui));
            full.textures_delta.clear();
            shared.borrow_mut().apply(&full);
        });
        let h = Harness::builder().with_size(SCREEN).build_ui_state(
            |ui, app: &mut CadApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
        h.ctx.set_embed_viewports(false);
        let mut d = Desktop { h, os, time: 0.0 };
        d.frames(4);
        d
    }

    fn frame(&mut self) {
        self.time += 1.0 / 60.0;
        let infos = self.os.borrow().infos();
        let input = self.h.input_mut();
        input.viewports = infos;
        input.time = Some(self.time);
        self.h.step();
        let full = self.h.output().clone();
        self.os.borrow_mut().apply(&full);
    }

    fn frames(&mut self, n: usize) {
        for _ in 0..n {
            self.frame();
        }
    }

    /// Drag with the pointer from `from` to `to` in 12 steps and let go; the drop previews seen
    /// on the way.
    fn drag(&mut self, from: Pos2, to: Pos2) -> Vec<Option<String>> {
        self.h.event(Event::PointerMoved(from));
        self.h.event(press(from, true));
        self.frame();
        let mut previews = Vec::new();
        for k in 1..=12 {
            self.h.event(Event::PointerMoved(from + (to - from) * (k as f32 / 12.0)));
            self.frame();
            previews.push(draftcraft_ui_egui::docking::ribbon_drop_preview(&self.h.ctx));
        }
        self.h.event(press(to, false));
        self.frames(6);
        previews
    }

    /// Tear `title`'s panel off the Home tab by dragging its title strip down onto the drawing,
    /// as a user does.
    fn tear_off(&mut self, title: &str) -> Panel {
        let strip = self.h.get_by_label(&format!("{title} panel")).rect().center();
        let strip = pos2(strip.x as f32, strip.y as f32);
        self.drag(strip, strip + vec2(60.0, 260.0));
        let panel = Panel::Ribbon { tab: "Home", panel: if title == "Draw" { "Draw" } else { "Modify" } };
        assert!(self.floating(&panel), "{title} torn off: {:?}", self.h.state().ui.docking.layout.floating);
        panel
    }

    fn floating(&self, panel: &Panel) -> bool {
        self.h.state().ui.docking.layout.floating.iter().any(|w| w.panels().any(|p| p == panel))
    }

    fn docked(&self, panel: &Panel) -> bool {
        self.h.state().ui.docking.layout.contains(panel) && !self.floating(panel)
    }

    /// The middle of the torn-off window's title bar, as drawn this frame.
    fn title_bar(&self, panel: &Panel) -> Pos2 {
        let hits = DockArea::<Panel>::hit_rects(&self.h.ctx, area_id());
        hits.iter()
            .find(|(h, _)| matches!(h, Hit::Title(p) if p == panel))
            .map(|(_, r)| r.center())
            .unwrap_or_else(|| panic!("a title bar for {panel:?}: {hits:?}"))
    }

    /// The torn-off windows that opened as OS windows.
    fn os_windows(&self) -> usize {
        self.os.borrow().windows.len()
    }
}

#[test]
fn a_torn_off_ribbon_panel_stays_inside_the_main_window() {
    let mut d = Desktop::new();
    d.tear_off("Draw");
    d.frames(3);
    assert_eq!(d.os_windows(), 0, "no OS window, so the window system never takes the drag");
    // A palette floated beside it (Layers) still gets its own OS window.
    draftcraft_ui_egui::docking::command(d.h.state_mut(), false, &serde_json::json!({"operation":"open","panel":"layers"})).unwrap();
    draftcraft_ui_egui::docking::command(
        d.h.state_mut(),
        false,
        &serde_json::json!({"operation":"float","panel":"layers","rect":[600.0, 200.0, 280.0, 300.0]}),
    )
    .unwrap();
    d.frames(4);
    assert_eq!(d.os_windows(), 1, "Layers floats in an OS window as before");
}

fn edge_test(to: Pos2, edge: &str) {
    let mut d = Desktop::new();
    let draw = d.tear_off("Draw");
    let bar = d.title_bar(&draw);
    let previews = d.drag(bar, to);
    assert_eq!(previews.last().cloned().flatten().as_deref(), Some(edge), "the {edge} band shows while dragging: {previews:?}");
    assert!(d.docked(&draw), "docked at the {edge}: {:?}", d.h.state().ui.docking.layout.floating);
}

#[test]
fn dragged_to_the_left_edge_it_shows_the_band_and_docks() {
    edge_test(pos2(2.0, 420.0), "left");
}

#[test]
fn dragged_to_the_right_edge_it_shows_the_band_and_docks() {
    edge_test(pos2(SCREEN.x - 3.0, 420.0), "right");
}

#[test]
fn dragged_over_the_command_line_it_docks_at_the_bottom() {
    // Let go over the command line and status bar, 25 px above the window's bottom.
    edge_test(pos2(640.0, SCREEN.y - 25.0), "bottom");
}

#[test]
fn let_go_in_the_middle_it_keeps_floating() {
    let mut d = Desktop::new();
    let draw = d.tear_off("Draw");
    let bar = d.title_bar(&draw);
    let previews = d.drag(bar, pos2(760.0, 420.0));
    assert!(previews.iter().all(Option::is_none), "{previews:?}");
    assert!(d.floating(&draw), "still floating, not returned to the ribbon");
}

#[test]
fn a_second_tear_off_dragged_onto_the_first_joins_it() {
    let mut d = Desktop::new();
    let draw = d.tear_off("Draw");
    // Move Draw clear of the ribbon, then tear off Modify and drag it onto Draw.
    let bar = d.title_bar(&draw);
    d.drag(bar, pos2(400.0, 420.0));
    let modify = d.tear_off("Modify");
    let bar = d.title_bar(&modify);
    let onto = d.title_bar(&draw) + vec2(0.0, 40.0);
    let previews = d.drag(bar, onto);
    assert_eq!(previews.last().cloned().flatten().as_deref(), Some("join"), "{previews:?}");
    let layout = &d.h.state().ui.docking.layout;
    let windows: Vec<_> = layout.floating.iter().filter(|w| w.panels().any(|p| *p == draw || *p == modify)).collect();
    assert_eq!(windows.len(), 1, "one window holds both: {:?}", layout.floating);
    assert!(windows[0].contains(&draw) && windows[0].contains(&modify));
    // The joined pair drags to an edge and docks together.
    let bar = d.title_bar(&draw);
    d.drag(bar, pos2(2.0, 420.0));
    assert!(d.docked(&draw) && d.docked(&modify), "{:?}", d.h.state().ui.docking.layout.floating);
}

#[test]
fn a_docked_tear_off_drags_out_again() {
    let mut d = Desktop::new();
    let draw = d.tear_off("Draw");
    let bar = d.title_bar(&draw);
    d.drag(bar, pos2(2.0, 420.0));
    assert!(d.docked(&draw));
    d.frames(3);
    let hits = DockArea::<Panel>::hit_rects(&d.h.ctx, area_id());
    let grip = hits
        .iter()
        .find(|(h, _)| matches!(h, Hit::DragBar(p) | Hit::Tab(p) if *p == draw))
        .map(|(_, r)| r.center())
        .unwrap_or_else(|| panic!("a grip on the docked panel: {hits:?}"));
    d.drag(grip, pos2(760.0, 420.0));
    assert!(d.floating(&draw), "dragged out, it floats again");
    assert_eq!(d.os_windows(), 0, "inside the main window");
}
