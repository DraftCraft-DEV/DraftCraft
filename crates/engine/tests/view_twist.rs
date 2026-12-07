//! The view twist (VIEWTWIST): DVIEW TWist turns the Model tab's view, ZOOM Previous turns it
//! back, each VPORTS tile keeps its own (DXF VPORT group 51), and VIEW Save/Restore keep it.

use draftcraft_engine::geom::Vec2;
use draftcraft_engine::{Session, View, sysvars};
use serde_json::json;

fn session() -> Session {
    let mut s = Session::new();
    s.viewport_px = (1200.0, 800.0);
    s.execute("line", &json!({ "points": [[0, 0], [100, 50]] })).unwrap();
    s.execute("view.set", &json!({ "center": [10, 10], "height": 20 })).unwrap();
    s
}

fn typed(s: &mut Session, lines: &[&str]) {
    for l in lines {
        s.cmdline(l).unwrap();
    }
}

fn view(s: &Session) -> View {
    s.state().unwrap().view()
}

fn twist_deg(s: &Session) -> f64 {
    view(s).twist.to_degrees()
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn dview_twist_sets_viewtwist_and_zoom_previous_turns_it_back() {
    let mut s = session();
    assert_eq!(view(&s).twist, 0.0);
    typed(&mut s, &["dview", "", "tw", "30", ""]);
    assert!(near(twist_deg(&s), 30.0), "twist {}", twist_deg(&s));
    let vt = sysvars::get(&s, "VIEWTWIST").and_then(|v| v.as_f64()).unwrap();
    assert!(near(vt, 30.0), "VIEWTWIST {vt}");
    // Only the twist changed; the view is not an undo step.
    assert_eq!((view(&s).center, view(&s).height), (Vec2::new(10.0, 10.0), 20.0));
    assert_eq!(s.state().unwrap().undo.len(), 1, "just the line");
    // Zooming keeps the twist; ZOOM Previous steps back through it.
    s.execute("zoom", &json!({ "mode": "in" })).unwrap();
    assert!(near(twist_deg(&s), 30.0));
    s.execute("zoom", &json!({ "mode": "previous" })).unwrap();
    s.execute("zoom", &json!({ "mode": "previous" })).unwrap();
    assert_eq!(view(&s).twist, 0.0);
    assert!(sysvars::is_read_only("VIEWTWIST"));
    // JSON form; negative angles wrap into 0..360.
    s.execute("dview", &json!({ "twist": -90 })).unwrap();
    assert!(near(twist_deg(&s), 270.0));
    // The 3D options are not available yet; the command carries on.
    typed(&mut s, &["dview", "", "ca", ""]);
    assert!(s.current_prompt().is_none());
    // Not in a layout.
    let layout = s.doc().unwrap().layouts.first().map(|l| l.name.clone()).unwrap();
    s.execute("layout.set", &json!({ "name": layout })).unwrap();
    assert!(s.execute("dview", &json!({ "twist": 10 })).is_err());
}

const PAPER: &str = "This command is not available in Paper space.";

#[test]
fn dview_in_paper_space_says_it_is_not_available() {
    let mut s = session();
    let layout = s.doc().unwrap().layouts.first().map(|l| l.name.clone()).unwrap();
    s.execute("layout.set", &json!({ "name": layout })).unwrap();
    let e = s.execute("dview", &json!({ "twist": 10 })).unwrap_err();
    assert_eq!(e.to_string(), PAPER);
    // Typed, it is refused as it starts: no prompt is left open.
    let e = s.cmdline("dview").unwrap_err();
    assert_eq!(e.to_string(), PAPER);
    assert!(s.current_prompt().is_none());
    // view.set can't turn a layout's view either (an untwisted one is fine).
    let e = s.execute("view.set", &json!({ "center": [0, 0], "height": 5, "twist": 15 })).unwrap_err();
    assert_eq!(e.to_string(), PAPER);
    s.execute("view.set", &json!({ "center": [0, 0], "height": 5 })).unwrap();
    assert_eq!(view(&s).twist, 0.0);
}

#[test]
fn a_single_untiled_view_keeps_its_twist_through_a_dxf_round_trip() {
    let mut s = session();
    s.execute("dview", &json!({ "twist": 30 })).unwrap();
    assert!(s.model_tiles().len() <= 1, "untiled");
    let dxf = draftcraft_io::write_dxf(s.doc().unwrap());
    let lines: Vec<&str> = dxf.lines().map(str::trim).collect();
    let written = lines.windows(2).any(|w| w[0] == "51" && w[1].parse::<f64>().is_ok_and(|a| near(a, 30.0)));
    assert!(written, "the lone *ACTIVE VPORT carries group 51");
    let back = draftcraft_io::read_dxf(dxf.as_bytes()).unwrap();
    let mut o = Session::new();
    o.viewport_px = (1200.0, 800.0);
    o.open_drawing(back.clone(), "single", None);
    assert!(near(twist_deg(&o), 30.0), "twist {}", twist_deg(&o));
    assert!(o.model_tiles().len() <= 1, "still untiled");
    // And again: saved from the reopened session, it is still turned.
    let again = draftcraft_io::read_dxf(draftcraft_io::write_dxf(o.doc().unwrap()).as_bytes()).unwrap();
    let mut o2 = Session::new();
    o2.viewport_px = (1200.0, 800.0);
    o2.open_drawing(again, "again", None);
    assert!(near(twist_deg(&o2), 30.0));
    // Turned back (ZOOM Previous here), the drawing keeps no twist.
    s.execute("zoom", &json!({ "mode": "previous" })).unwrap();
    assert_eq!(view(&s).twist, 0.0);
    let back = draftcraft_io::read_dxf(draftcraft_io::write_dxf(s.doc().unwrap()).as_bytes()).unwrap();
    let mut o3 = Session::new();
    o3.viewport_px = (1200.0, 800.0);
    o3.open_drawing(back, "plain", None);
    assert_eq!(view(&o3).twist, 0.0);
}

#[test]
fn zoom_extents_fits_in_the_twisted_frame() {
    let mut s = session();
    s.execute("dview", &json!({ "twist": 90 })).unwrap();
    s.execute("zoom", &json!({ "mode": "extents" })).unwrap();
    let v = view(&s);
    // Turned a quarter, the 100 x 50 line's box stands 100 high on screen.
    assert!(near(v.twist.to_degrees(), 90.0));
    assert!((v.center - Vec2::new(50.0, 25.0)).len() < 1e-6, "{:?}", v.center);
    assert!(near(v.height, 105.0), "height {}", v.height);
}

#[test]
fn each_tile_keeps_its_twist_through_a_dxf_round_trip() {
    let mut s = session();
    s.execute("-vports", &json!({ "option": "2", "arrangement": "vertical" })).unwrap();
    s.execute("dview", &json!({ "twist": 30 })).unwrap();
    let first = s.model_tiles().iter().position(|t| t.active).unwrap();
    s.activate_tile(1 - first).unwrap();
    assert_eq!(view(&s).twist, 0.0, "the other tile has its own twist");
    s.execute("dview", &json!({ "twist": 60 })).unwrap();
    let mut tw: Vec<f64> = s.model_tiles().iter().map(|t| t.view.twist.to_degrees()).collect();
    tw.sort_by(f64::total_cmp);
    assert!(near(tw[0], 30.0) && near(tw[1], 60.0), "{tw:?}");
    // Switching back shows the first tile's twist again.
    s.activate_tile(first).unwrap();
    assert!(near(twist_deg(&s), 30.0));
    // A saved configuration keeps both twists through DXF (VPORT group 51).
    s.execute("-vports", &json!({ "option": "save", "name": "Pair" })).unwrap();
    let dxf = draftcraft_io::write_dxf(s.doc().unwrap());
    let lines: Vec<&str> = dxf.lines().map(str::trim).collect();
    let written = lines.windows(2).any(|w| w[0] == "51" && w[1].parse::<f64>().is_ok_and(|a| near(a, 30.0)));
    assert!(written, "group 51 written");
    let back = draftcraft_io::read_dxf(dxf.as_bytes()).unwrap();
    let pair = back.vports.iter().find(|c| c.name == "Pair").unwrap();
    let mut tw: Vec<f64> = pair.tiles.iter().map(|t| t.twist.to_degrees()).collect();
    tw.sort_by(f64::total_cmp);
    assert!(near(tw[0], 30.0) && near(tw[1], 60.0), "{tw:?}");
    // Opened, restoring the configuration shows each tile turned as saved.
    let mut o = Session::new();
    o.viewport_px = (1200.0, 800.0);
    o.open_drawing(back, "pair", None);
    o.execute("-vports", &json!({ "option": "restore", "name": "Pair" })).unwrap();
    let mut tw: Vec<f64> = o.model_tiles().iter().map(|t| t.view.twist.to_degrees()).collect();
    tw.sort_by(f64::total_cmp);
    assert!(near(tw[0], 30.0) && near(tw[1], 60.0), "{tw:?}");
}

#[test]
fn opening_a_tiled_drawing_shows_the_current_tile_twisted() {
    let mut s = session();
    s.execute("dview", &json!({ "twist": 45 })).unwrap();
    s.execute("-vports", &json!({ "option": "2" })).unwrap();
    let back = draftcraft_io::read_dxf(draftcraft_io::write_dxf(s.doc().unwrap()).as_bytes()).unwrap();
    let mut o = Session::new();
    o.viewport_px = (1200.0, 800.0);
    o.open_drawing(back, "tiled", None);
    assert!(near(twist_deg(&o), 45.0), "twist {}", twist_deg(&o));
}

#[test]
fn view_save_and_restore_keep_the_twist() {
    let mut s = session();
    s.execute("dview", &json!({ "twist": 30 })).unwrap();
    s.execute("view", &json!({ "option": "save", "name": "Turned" })).unwrap();
    let saved = s.doc().unwrap().views.iter().find(|v| v.name == "Turned").map(|v| v.twist.to_degrees()).unwrap();
    assert!(near(saved, 30.0));
    s.execute("dview", &json!({ "twist": 0 })).unwrap();
    s.execute("view.set", &json!({ "center": [80, 40], "height": 3 })).unwrap();
    assert_eq!(view(&s).twist, 0.0);
    s.execute("view", &json!({ "option": "restore", "name": "Turned" })).unwrap();
    assert!(near(twist_deg(&s), 30.0));
    assert!((view(&s).center - Vec2::new(10.0, 10.0)).len() < 1e-9);
    // view.set keeps the twist unless given one.
    s.execute("view.set", &json!({ "center": [0, 0], "height": 5 })).unwrap();
    assert!(near(twist_deg(&s), 30.0));
    s.execute("view.set", &json!({ "center": [0, 0], "height": 5, "twist": 15 })).unwrap();
    assert!(near(twist_deg(&s), 15.0));
}

/// Several 3D viewports: VPORTS in a 3D view gives every tile that view; each tile then keeps its
/// own 3D view (or plan view), and making a tile current shows it.
#[cfg(feature = "solids")]
#[test]
fn each_tile_keeps_its_own_3d_view() {
    let mut s = session();
    s.execute("vpoint", &json!({ "view": "swiso" })).unwrap();
    let iso = s.view3d().expect("a 3D view");
    s.execute("-vports", &json!({ "option": "2", "arrangement": "vertical" })).unwrap();
    let tiles = s.model_tiles();
    assert_eq!(tiles.len(), 2);
    assert!(tiles.iter().all(|t| t.view3d.is_some_and(|v| v.dir == iso.dir)), "both tiles start in the 3D view");
    // The other tile goes to a front view, then to its plan view.
    let first = tiles.iter().position(|t| t.active).unwrap();
    s.activate_tile(1 - first).unwrap();
    s.execute("vpoint", &json!({ "view": "front" })).unwrap();
    let front = s.view3d().expect("front");
    assert!(front.dir != iso.dir);
    let tiles = s.model_tiles();
    assert!(tiles[first].view3d.is_some_and(|v| v.dir == iso.dir), "the first tile kept its view");
    assert!(tiles[1 - first].view3d.is_some_and(|v| v.dir == front.dir));
    s.execute("plan", &json!({})).unwrap();
    assert!(s.view3d().is_none());
    // Back to the first tile: its 3D view again; the other shows its plan view.
    s.activate_tile(first).unwrap();
    assert!(s.view3d().is_some_and(|v| v.dir == iso.dir));
    assert!(s.model_tiles()[1 - first].view3d.is_none());
    // Back to one viewport: the current tile's view stays.
    s.execute("-vports", &json!({ "option": "single" })).unwrap();
    assert!(s.model_tiles().is_empty() && s.view3d().is_some_and(|v| v.dir == iso.dir));
}

/// Each tile's 3D view goes into the drawing file and comes back when it is opened: the current
/// tile's in the drawing area, the other's in its tile, with its visual style and perspective
/// (DXF and DWG VPORT records).
#[cfg(feature = "solids")]
#[test]
fn each_tiles_3d_view_survives_save_and_open() {
    use draftcraft_engine::cmd::file::{IoHooks, set_io};
    set_io(IoHooks {
        read: |b, name| draftcraft_io::read(b, name).map_err(|e| e.to_string()),
        write: |d, name| draftcraft_io::write(d, name).map_err(|e| e.to_string()),
        plot: None,
    });
    for ext in ["dxf", "dwg"] {
        let mut s = session();
        s.execute("vpoint", &json!({ "view": "swiso" })).unwrap();
        s.execute("vscurrent", &json!({ "style": "conceptual" })).unwrap();
        s.execute("-vports", &json!({ "option": "2", "arrangement": "vertical" })).unwrap();
        let first = s.model_tiles().iter().position(|t| t.active).unwrap();
        s.activate_tile(1 - first).unwrap();
        s.execute("vpoint", &json!({ "view": "front" })).unwrap();
        s.execute("vscurrent", &json!({ "style": "xray" })).unwrap();
        s.execute("perspective", &json!({ "on": true })).unwrap();
        let (front, iso) = (s.view3d().unwrap(), s.model_tiles()[first].view3d.unwrap());
        let path = std::env::temp_dir().join(format!("draftcraft-tiles3d-{}.{ext}", std::process::id()));
        s.execute("saveas", &json!({ "path": path.to_string_lossy() })).unwrap();
        let mut o = Session::new();
        o.viewport_px = (1200.0, 800.0);
        o.execute("open", &json!({ "path": path.to_string_lossy() })).unwrap();
        let _ = std::fs::remove_file(&path);
        // The tile that was current when saved is current again, in its own view.
        let shown = o.view3d().unwrap_or_else(|| panic!("{ext}: a 3D view"));
        let same = |a: &draftcraft_engine::view3d::View3d, b: &draftcraft_engine::view3d::View3d| {
            (a.dir - b.dir).len() < 1e-9
                && (a.center - b.center).len() < 1e-6
                && (a.height - b.height).abs() < 1e-6
                && (a.axes().1 - b.axes().1).len() < 1e-9
                && (a.style, a.perspective) == (b.style, b.perspective)
                && (!a.perspective || ((a.focus - b.focus).abs() < 1e-6 && (a.lens - b.lens).abs() < 1e-9))
        };
        assert!(same(&shown, &front), "{ext}: {shown:?} vs {front:?}");
        let tiles = o.model_tiles();
        assert_eq!(tiles.len(), 2, "{ext}");
        let other = tiles.iter().find(|t| !t.active).and_then(|t| t.view3d).unwrap_or_else(|| panic!("{ext}: the other tile's 3D view"));
        assert!(same(&other, &iso), "{ext}: {other:?} vs {iso:?}");
        // Back in the plan view everywhere, a save keeps no 3D view.
        o.execute("plan", &json!({})).unwrap();
        let other = tiles.iter().position(|t| !t.active).unwrap();
        o.activate_tile(other).unwrap();
        o.execute("plan", &json!({})).unwrap();
        o.execute("saveas", &json!({ "path": path.to_string_lossy() })).unwrap();
        let mut p = Session::new();
        p.execute("open", &json!({ "path": path.to_string_lossy() })).unwrap();
        let _ = std::fs::remove_file(&path);
        assert!(p.view3d().is_none() && p.model_tiles().iter().all(|t| t.view3d.is_none()), "{ext}: plan views");
    }
}
