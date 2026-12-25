//! Double-clicking a ribbon tab, or the empty part of the tab row, collapses or restores the ribbon.

use draftcraft_engine::Session;
use draftcraft_ui_egui::{CadApp, Services};
use egui::accesskit::Role;
use egui::{Event, Modifiers, PointerButton, Pos2, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

fn harness() -> Harness<'static, CadApp> {
    let app = CadApp::new(Session::new(), Services::default());
    // 60 frames a second: the default step (0.25 s) spreads two clicks past the double-click delay.
    let mut h = Harness::builder().with_size(vec2(1600.0, 1000.0)).with_step_dt(1.0 / 60.0).build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(5);
    h
}

fn tab_names(h: &Harness<'_, CadApp>) -> Vec<String> {
    let mut v: Vec<(f32, String)> = h
        .get_all_by_role(Role::Tab)
        .filter(|n| (32.0..58.0).contains(&n.rect().center().y))
        .filter_map(|n| n.accesskit_node().label().map(|l| (n.rect().min.x, l.to_string())))
        .collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v.into_iter().map(|t| t.1).collect()
}

fn tab_pos(h: &Harness<'_, CadApp>, name: &str) -> Pos2 {
    h.get_all_by_role_and_label(Role::Tab, name).find(|n| (32.0..58.0).contains(&n.rect().center().y)).map(|n| n.rect().center()).unwrap_or_default()
}

fn click(h: &mut Harness<'_, CadApp>, pos: Pos2) {
    h.event(Event::PointerMoved(pos));
    h.run_steps(2);
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        h.run_steps(1);
    }
}

fn double_click(h: &mut Harness<'_, CadApp>, pos: Pos2) {
    h.event(Event::PointerMoved(pos));
    h.run_steps(2);
    for _ in 0..2 {
        for pressed in [true, false] {
            h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
            h.run_steps(1);
        }
    }
    // Past the double-click delay, so the next pair of clicks is a new double-click, not a triple.
    h.run_steps(30);
}

/// The empty part of the tab row, right of the tabs and the minimize switch.
fn strip_pos(h: &Harness<'_, CadApp>) -> Pos2 {
    pos2(1200.0, tab_pos(h, "Home").y)
}

fn state(h: &Harness<'_, CadApp>) -> (bool, String) {
    (h.state().ui.ribbon_minimized, h.state().ui.ribbon_tab.clone())
}

#[test]
fn double_click_selected_tab_toggles_both_ways() {
    let mut h = harness();
    let home = tab_pos(&h, "Home");
    assert_eq!(state(&h), (false, "Home".into()));
    double_click(&mut h, home);
    assert_eq!(state(&h), (true, "Home".into()));
    double_click(&mut h, home);
    assert_eq!(state(&h), (false, "Home".into()));
    double_click(&mut h, home);
    assert_eq!(state(&h), (true, "Home".into()));
}

#[test]
fn double_click_other_tab_collapses_and_selects_it() {
    let mut h = harness();
    let other = tab_names(&h).into_iter().find(|n| n != "Home").unwrap();
    let pos = tab_pos(&h, &other);
    double_click(&mut h, pos);
    assert_eq!(state(&h), (true, other.clone()));
}

#[test]
fn double_click_tab_of_collapsed_ribbon_opens_it() {
    let mut h = harness();
    h.state_mut().ui.ribbon_minimized = true;
    h.run_steps(3);
    for name in [None, Some(tab_names(&h).into_iter().find(|n| n != "Home").unwrap())] {
        h.state_mut().ui.ribbon_minimized = true;
        h.run_steps(3);
        let pos = tab_pos(&h, name.as_deref().unwrap_or("Home"));
        double_click(&mut h, pos);
        assert_eq!(state(&h), (false, name.clone().unwrap_or_else(|| "Home".into())), "{name:?}");
    }
}

#[test]
fn double_click_empty_tab_row_toggles_both_ways() {
    let mut h = harness();
    let p = strip_pos(&h);
    double_click(&mut h, p);
    assert_eq!(state(&h), (true, "Home".into()));
    let p = strip_pos(&h);
    double_click(&mut h, p);
    assert_eq!(state(&h), (false, "Home".into()));
}

#[test]
fn single_click_only_selects_a_tab() {
    let mut h = harness();
    let other = tab_names(&h).into_iter().find(|n| n != "Home").unwrap();
    let pos = tab_pos(&h, &other);
    click(&mut h, pos);
    assert_eq!(state(&h), (false, other.clone()));
    h.run_steps(30);
    // A second single click on the selected tab no longer collapses the ribbon.
    click(&mut h, pos);
    assert_eq!(state(&h), (false, other.clone()));
    h.run_steps(30);
    let p = tab_pos(&h, "Home");
    click(&mut h, p);
    assert_eq!(state(&h), (false, "Home".into()));
}

#[test]
fn single_click_on_collapsed_ribbon_opens_it_on_that_tab() {
    let mut h = harness();
    let other = tab_names(&h).into_iter().find(|n| n != "Home").unwrap();
    h.state_mut().ui.ribbon_minimized = true;
    h.run_steps(3);
    let pos = tab_pos(&h, &other);
    click(&mut h, pos);
    assert_eq!(state(&h), (false, other));
}

#[test]
fn minimize_switch_still_works() {
    let mut h = harness();
    h.get_by_label("Minimize the ribbon").click();
    h.run_steps(3);
    assert!(h.state().ui.ribbon_minimized);
    h.get_by_label("Minimize the ribbon").click();
    h.run_steps(3);
    assert!(!h.state().ui.ribbon_minimized);
}
