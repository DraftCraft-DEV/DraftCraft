#![allow(clippy::unwrap_used, clippy::panic)]

use draftcraft_engine::ucs::UcsFrame;
use draftcraft_engine::view3d::{View3d, VisualStyle};
use draftcraft_geom::{Vec2, Vec3};
use egui::{Rect, pos2, vec2};

use super::super::Proj;
use super::*;

fn rect() -> Rect {
    Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0))
}

/// A view along `dir` framing 60 drawing units high round the origin.
fn proj(dir: Vec3) -> Proj {
    let v = View3d::new(dir, Vec2::new(0.0, 0.0), 60.0, VisualStyle::Wireframe).unwrap();
    Proj::new(&v, rect())
}

fn gizmo(pr: &Proj, kind: Kind) -> Gizmo {
    Gizmo::new(pr, Vec3::new(1.0, 2.0, 3.0), &UcsFrame::default(), kind).unwrap()
}

fn close(a: Vec3, b: Vec3) -> bool {
    (a - b).len() < 1e-6
}

#[test]
fn defaultgizmo_picks_the_gizmo() {
    assert_eq!(Kind::of(0), Some(Kind::Move));
    assert_eq!(Kind::of(1), Some(Kind::Rotate));
    assert_eq!(Kind::of(2), Some(Kind::Scale));
    assert_eq!(Kind::of(3), None);
    assert_eq!(Kind::of(200), None);
}

#[test]
fn angles_keep_to_whole_degrees_and_to_15_near_them() {
    assert_eq!(snap_angle(13.0), 15.0);
    assert_eq!(snap_angle(44.4), 45.0);
    assert_eq!(snap_angle(40.6), 41.0);
    assert_eq!(snap_angle(90.2), 90.0);
    assert_eq!(snap_angle(-13.6), -15.0);
    assert_eq!(snap_angle(-20.4), -20.0);
}

#[test]
fn the_gizmo_is_the_same_size_on_screen_however_far_the_view_is_zoomed() {
    let pr = proj(Vec3::new(1.0, -1.0, -1.0));
    let g = gizmo(&pr, Kind::Move);
    let px = (pr.screen(g.end(0)) - pr.screen(g.o)).length();
    // X runs across a south-east view at a slant: the gizmo's length is measured across it.
    assert!(px > 0.5 * SIZE && px <= SIZE + 0.5, "{px}");
    let v = View3d::new(Vec3::new(1.0, -1.0, -1.0), Vec2::new(0.0, 0.0), 6000.0, VisualStyle::Wireframe).unwrap();
    let far = Proj::new(&v, rect());
    let g2 = gizmo(&far, Kind::Move);
    assert!((g2.len / g.len - 100.0).abs() < 0.1, "{}", g2.len / g.len);
}

#[test]
fn dragging_an_arrow_moves_along_its_axis_only() {
    let pr = proj(Vec3::new(1.0, -1.0, -1.0));
    let g = gizmo(&pr, Kind::Move);
    let (c, ex) = (pr.screen(g.o), pr.screen(g.end(0)));
    let grab = c + (ex - c) * 0.7;
    assert_eq!(g.hit(&pr, grab), Some(Part::Axis(0)));
    assert_eq!(g.hit(&pr, c), Some(Part::Middle));
    assert_eq!(g.hit(&pr, pos2(5.0, 5.0)), None);
    // Pulled along its arrow and off to one side: only the part along X counts.
    let to = grab + (ex - c) * 0.5 + vec2(0.0, 40.0);
    let Some(Change::Move(d)) = g.change(&pr, Part::Axis(0), grab, to) else { panic!() };
    assert!(d.x > 0.0 && d.y.abs() < 1e-9 && d.z.abs() < 1e-9, "{d:?}");
    // Back where it was taken: no move.
    let Some(Change::Move(d)) = g.change(&pr, Part::Axis(0), grab, grab) else { panic!() };
    assert!(d.len() < 1e-9);
}

#[test]
fn a_plane_square_moves_in_its_plane() {
    let pr = proj(Vec3::new(1.0, -1.0, -1.0));
    let g = gizmo(&pr, Kind::Move);
    let sq = g.square(0).map(|p| pr.screen(p));
    let inside = pos2((sq[0].x + sq[2].x) / 2.0, (sq[0].y + sq[2].y) / 2.0);
    assert_eq!(g.hit(&pr, inside), Some(Part::Plane(0)));
    let Some(Change::Move(d)) = g.change(&pr, Part::Plane(0), inside, inside + vec2(30.0, -12.0)) else { panic!() };
    assert!(d.len() > 1e-3 && d.z.abs() < 1e-9, "the XY square keeps Z: {d:?}");
    // The middle moves in the view plane: across the line of sight.
    let Some(Change::Move(d)) = g.change(&pr, Part::Middle, inside, inside + vec2(30.0, -12.0)) else { panic!() };
    assert!(d.dot(pr.dir).abs() < 1e-9 && d.len() > 1e-3);
}

#[test]
fn an_arrow_seen_end_on_does_not_move() {
    // Looking straight down Z: the Z arrow is a dot, and its line can't be followed.
    let pr = proj(Vec3::new(0.0, 0.0, -1.0));
    let g = gizmo(&pr, Kind::Move);
    assert!(g.change(&pr, Part::Axis(2), pos2(400.0, 300.0), pos2(450.0, 300.0)).is_none());
}

#[test]
fn a_ring_seen_open_turns_by_the_angle_swept_round_it() {
    // From above, the Z ring is a circle; a quarter of the way round it counter-clockwise on
    // screen is a quarter turn about +Z.
    let pr = proj(Vec3::new(0.0, 0.0, -1.0));
    let g = gizmo(&pr, Kind::Rotate);
    let c = pr.screen(g.o);
    let r = (pr.screen(g.o + Vec3::X * (g.len * 0.85)) - c).length();
    let east = c + vec2(r, 0.0);
    let north = c + vec2(0.0, -r);
    assert_eq!(g.hit(&pr, east), Some(Part::Ring(2)));
    let Some(Change::Rotate(axis, deg)) = g.change(&pr, Part::Ring(2), east, north) else { panic!() };
    assert!(close(axis, Vec3::Z) && (deg - 90.0).abs() < 1e-9, "{axis:?} {deg}");
    let Some(Change::Rotate(_, deg)) = g.change(&pr, Part::Ring(2), north, east) else { panic!() };
    assert!((deg + 90.0).abs() < 1e-9, "{deg}");
}

#[test]
fn a_ring_seen_edge_on_turns_with_the_pointer_along_it() {
    // From above, the X ring is a line through the middle: dragging along it still turns.
    let pr = proj(Vec3::new(0.0, 0.0, -1.0));
    let g = gizmo(&pr, Kind::Rotate);
    let c = pr.screen(g.o);
    let r = (pr.screen(g.o + Vec3::Y * (g.len * 0.85)) - c).length();
    let at = c + vec2(0.0, -r * 0.5);
    assert_eq!(g.hit(&pr, at), Some(Part::Ring(0)));
    let Some(Change::Rotate(axis, deg)) = g.change(&pr, Part::Ring(0), at, at + vec2(0.0, -40.0)) else { panic!() };
    assert!(close(axis, Vec3::X) && deg.abs() >= 1.0, "{axis:?} {deg}");
}

#[test]
fn the_scale_gizmo_scales_by_how_far_the_pointer_goes_from_the_middle() {
    let pr = proj(Vec3::new(1.0, -1.0, -1.0));
    let g = gizmo(&pr, Kind::Scale);
    let (c, ex) = (pr.screen(g.o), pr.screen(g.end(0)));
    assert_eq!(g.hit(&pr, ex), Some(Part::Middle));
    let Some(Change::Scale(f)) = g.change(&pr, Part::Middle, ex, c + (ex - c) * 2.0) else { panic!() };
    assert!((f - 2.0).abs() < 1e-9, "{f}");
    // Pulled in past the middle it stays above zero.
    let Some(Change::Scale(f)) = g.change(&pr, Part::Middle, ex, c - (ex - c) * 3.0) else { panic!() };
    assert!(f > 0.0, "{f}");
}

#[test]
fn a_change_is_the_transform_the_command_makes() {
    let o = Vec3::new(1.0, 2.0, 3.0);
    let m = Change::Rotate(Vec3::Z, 90.0).matrix(o).unwrap();
    assert!(close(m.apply(o + Vec3::X), o + Vec3::Y));
    let m = Change::Scale(2.0).matrix(o).unwrap();
    assert!(close(m.apply(o + Vec3::X), o + Vec3::X * 2.0));
    assert!(Change::Move(Vec3::ZERO).is_none() && Change::Scale(1.0).is_none() && Change::Rotate(Vec3::Z, 0.0).is_none());
    assert!(!Change::Move(Vec3::X).is_none());
}

/// The whole round in the running interface: a box selected in a 3D view shows the move gizmo;
/// dragging its X arrow moves the box along X only, in one undo step, and it stays selected.
/// Clicking the Y arrow, moving and clicking again does the same along Y.
#[test]
fn dragging_the_x_arrow_moves_the_selected_box_along_x() {
    use draftcraft_engine::Session;
    use egui::{Event, Modifiers, PointerButton};
    use egui_kittest::Harness;
    use serde_json::json;

    let mut app = crate::CadApp::new(Session::new(), crate::Services::default());
    app.canvas.zoom_pending = false;
    let r = app.session.execute("box", &json!({"corner1": [0, 0], "corner2": [10, 10], "height": 10})).unwrap();
    let h = draftcraft_doc::Handle::parse_hex(r["handle"].as_str().unwrap()).unwrap();
    app.session.execute("vpoint.seiso", &json!({})).unwrap();
    app.session.set_selection(vec![h]);
    let mut hs = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_ui_state(
        |ui, app: &mut crate::CadApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        app,
    );
    hs.run_steps(4);
    let seen = shown(&hs.ctx).expect("the move gizmo shows on the selected box");
    assert_eq!(seen.kind, Kind::Move);
    let middle = |hs: &Harness<'_, crate::CadApp>| hs.state().session.middle3d(&[h]).unwrap();
    assert!((middle(&hs) - Vec3::new(5.0, 5.0, 5.0)).len() < 1e-6);
    let button = |hs: &mut Harness<'_, crate::CadApp>, p: Pos2, pressed: bool| {
        hs.event(Event::PointerMoved(p));
        hs.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        hs.run_steps(1);
    };
    let along = |a: Pos2, b: Pos2, f: f32| a + (b - a) * f;
    // Drag the X arrow out by most of its length again.
    let (c, ex) = (seen.center, seen.ends[0]);
    let from = along(c, ex, 0.7);
    let to = along(c, ex, 1.5);
    hs.event(Event::PointerMoved(from));
    hs.run_steps(1);
    button(&mut hs, from, true);
    for k in 1..=5 {
        hs.event(Event::PointerMoved(along(from, to, k as f32 / 5.0)));
        hs.run_steps(1);
    }
    button(&mut hs, to, false);
    hs.run_steps(2);
    let m = middle(&hs);
    assert!(m.x > 5.5 && (m.y - 5.0).abs() < 1e-6 && (m.z - 5.0).abs() < 1e-6, "moved along X only: {m:?}");
    assert_eq!(hs.state().session.selection(), vec![h], "the box stays selected");
    // One undo step puts it back.
    hs.state_mut().run("u", json!({})).unwrap();
    assert!((middle(&hs) - Vec3::new(5.0, 5.0, 5.0)).len() < 1e-6);

    // Click the Y arrow, move, click again.
    hs.state_mut().session.set_selection(vec![h]);
    hs.run_steps(3);
    let seen = shown(&hs.ctx).unwrap();
    let (c, ey) = (seen.center, seen.ends[1]);
    let at = along(c, ey, 0.7);
    hs.event(Event::PointerMoved(at));
    hs.run_steps(1);
    button(&mut hs, at, true);
    button(&mut hs, at, false);
    let to = along(c, ey, 1.4);
    for k in 1..=4 {
        hs.event(Event::PointerMoved(along(at, to, k as f32 / 4.0)));
        hs.run_steps(1);
    }
    assert!((middle(&hs) - Vec3::new(5.0, 5.0, 5.0)).len() < 1e-6, "nothing moves before the second click");
    button(&mut hs, to, true);
    button(&mut hs, to, false);
    hs.run_steps(2);
    let m = middle(&hs);
    assert!(m.y > 5.5 && (m.x - 5.0).abs() < 1e-6 && (m.z - 5.0).abs() < 1e-6, "moved along Y only: {m:?}");
}
