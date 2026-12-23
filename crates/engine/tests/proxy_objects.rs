//! Objects of other applications kept as read (proxies): picked by what they draw, erased as one
//! object when their class allows it, left where they are by Move, Rotate, Scale and Copy and kept
//! off the clipboard; PROXYSHOW says how they draw.

use draftcraft_engine::Session;
use draftcraft_engine::doc::geom::{Vec2, Vec3};
use draftcraft_engine::doc::{Circle, Common, Drawing, Entity, EntityKind, Handle, RawTag, Space, Unknown};
use serde_json::json;

/// A drawing with one proxy that draws a circle of radius 5 at (100, 50), of a class whose proxy
/// capability flags are `flags` (no CLASS record for `None`).
fn drawing_with(flags: Option<u32>) -> (Drawing, Handle) {
    let tag = |code: i32, value: &str| RawTag { code, value: value.into() };
    let mut d = Drawing::new_metric();
    let h = d.new_handle();
    let circle =
        Entity { handle: h, common: Common::default(), kind: EntityKind::Circle(Circle { center: Vec3::new(100.0, 50.0, 0.0), radius: 5.0 }) };
    let tags = vec![tag(100, "AcDbEntity"), tag(8, "0"), tag(100, "AcDbProxyEntity"), tag(90, "498"), tag(91, "500")];
    let u = Unknown { dxf_type: "ACAD_PROXY_ENTITY".into(), tags, graphics: vec![circle] };
    d.model.push(Entity::new(h, EntityKind::Unknown(u)));
    if let Some(f) = flags {
        let foreign = std::sync::Arc::make_mut(&mut d.foreign);
        foreign.classes.push(vec![tag(1, "PIPEPART"), tag(2, "AcSynthPipePart"), tag(3, "SynthPlant"), tag(90, &f.to_string())]);
        foreign.class_order = vec!["PIPEPART".into()];
    }
    (d, h)
}

fn open(d: Drawing) -> Session {
    let mut s = Session::empty();
    s.open_drawing(d, "proxy.dxf", None);
    s
}

/// One proxy of a class that allows everything but cloning (895).
fn session() -> (Session, Handle) {
    let (d, h) = drawing_with(Some(895));
    (open(d), h)
}

#[test]
fn a_proxy_is_picked_by_what_it_draws() {
    let (s, h) = session();
    let d = s.doc().unwrap();
    assert_eq!(draftcraft_engine::select::pick(d, &Space::Model, Vec2::new(105.0, 50.0), 0.5), Some(h));
    assert_eq!(draftcraft_engine::select::pick(d, &Space::Model, Vec2::new(0.0, 0.0), 0.5), None);
}

#[test]
fn moving_or_copying_a_proxy_leaves_it_alone() {
    let (mut s, h) = session();
    let before = s.doc().unwrap().clone();
    s.execute("move", &json!({"handles": [h.hex()], "delta": [10, 0]})).unwrap();
    s.execute("copy", &json!({"handles": [h.hex()], "delta": [10, 0]})).unwrap();
    s.execute("rotate", &json!({"handles": [h.hex()], "base": [0, 0], "angle": 90})).unwrap();
    assert_eq!(s.doc().unwrap().model.len(), 1);
    assert_eq!(s.doc().unwrap().entity(h).map(|e| e.kind.clone()), before.entity(h).map(|e| e.kind.clone()));
    assert!(s.log.iter().any(|l| l.contains("another application")), "{:?}", s.log);
}

#[test]
fn a_proxy_is_erased_as_one_object() {
    let (mut s, h) = session();
    s.execute("erase", &json!({"handles": [h.hex()]})).unwrap();
    assert!(s.doc().unwrap().model.is_empty());
    // Delete (Clear) too.
    let (mut s, h) = session();
    s.set_selection(vec![h]);
    s.execute("erase.selection", &json!({})).unwrap();
    assert!(s.doc().unwrap().model.is_empty());
}

/// A class that doesn't allow erasing (its flags), or one the drawing doesn't have, keeps its
/// objects through ERASE, Delete and Cut, as AutoCAD keeps such a proxy.
#[test]
fn a_proxy_its_class_forbids_erasing_stays() {
    for flags in [Some(0), Some(2), None] {
        let (d, h) = drawing_with(flags);
        let mut s = open(d);
        assert_eq!(s.execute("erase", &json!({"handles": [h.hex()]})).unwrap()["erased"], json!(0), "{flags:?}");
        s.set_selection(vec![h]);
        s.execute("erase.selection", &json!({})).unwrap();
        let _ = s.execute("cutclip", &json!({"handles": [h.hex()]}));
        assert!(s.doc().unwrap().entity(h).is_some(), "{flags:?}");
        assert!(s.log.iter().any(|l| l.contains("can't be erased")), "{:?}", s.log);
    }
}

/// Copying to the clipboard leaves a proxy out: its own data refers to objects a copy can't take
/// along. Cutting leaves it in the drawing.
#[test]
fn a_proxy_stays_off_the_clipboard() {
    let (mut s, h) = session();
    s.execute("line", &json!({"points": [[0, 0], [10, 0]]})).unwrap();
    let hs: Vec<String> = s.doc().unwrap().model.iter().map(|e| e.handle.hex()).collect();
    assert_eq!(hs.len(), 2);
    s.execute("copyclip", &json!({"handles": hs})).unwrap();
    assert_eq!(s.clipboard.len(), 1);
    assert!(s.clipboard.iter().all(|e| !matches!(e.kind, EntityKind::Unknown(_))), "{:?}", s.clipboard);
    assert!(s.log.iter().any(|l| l.contains("can't be copied")), "{:?}", s.log);
    let _ = s.execute("cutclip", &json!({"handles": [h.hex()]}));
    assert!(s.doc().unwrap().entity(h).is_some());
}

#[test]
fn proxyshow_says_how_proxies_draw() {
    let (mut s, h) = session();
    assert_eq!(s.execute("getvar", &json!({"name": "PROXYSHOW"})).unwrap()["value"], json!(1));
    let drawn = |s: &Session| {
        let d = s.doc().unwrap();
        let e = d.entity(h).unwrap();
        draftcraft_engine::render::build_entities(d, std::iter::once(e.as_ref()), &Default::default()).prims.len()
    };
    assert!(drawn(&s) > 0);
    s.execute("setvar", &json!({"name": "PROXYSHOW", "value": 0})).unwrap();
    assert_eq!(drawn(&s), 0);
    s.execute("setvar", &json!({"name": "PROXYSHOW", "value": 2})).unwrap();
    assert_eq!(drawn(&s), 1, "a box");
    assert!(s.execute("setvar", &json!({"name": "PROXYSHOW", "value": 3})).is_err() || s.doc().unwrap().header.i64("PROXYSHOW", 1) == 2);
}
