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

/// BLOCK leaves a proxy where it is, out of the definition, whether the selection is kept,
/// converted or deleted: a copy in the block would carry its application's data a second time.
#[test]
fn block_leaves_a_proxy_out() {
    for keep in ["convert", "delete", "retain"] {
        let (mut s, h) = session();
        let line = s.execute("line", &json!({"points": [[0, 0], [10, 0]]})).unwrap()["handles"][0].clone();
        s.execute("block", &json!({"name": "B", "base": [0, 0], "handles": [h.hex(), line], "keep": keep})).unwrap();
        let d = s.doc().unwrap();
        let b = d.block("B").unwrap();
        assert_eq!(b.entities.len(), 1, "{keep}");
        assert!(b.entities.iter().all(|e| !matches!(e.kind, EntityKind::Unknown(_))), "{keep}");
        assert!(d.entity(h).is_some(), "{keep}: the proxy stays");
        assert!(s.log.iter().any(|l| l.contains("can't be made into a block")), "{:?}", s.log);
    }
    // Only the proxy: no block is made.
    let (d, h) = drawing_with(Some(0));
    let mut s = open(d);
    assert!(s.execute("block", &json!({"name": "B", "base": [0, 0], "handles": [h.hex()], "keep": "delete"})).is_err());
    assert!(s.doc().unwrap().block("B").is_none());
    assert!(s.doc().unwrap().entity(h).is_some());
}

/// An associative array leaves a proxy out of its source block and in the drawing.
#[test]
fn an_associative_array_leaves_a_proxy_out() {
    let (mut s, h) = session();
    let line = s.execute("line", &json!({"points": [[0, 0], [10, 0]]})).unwrap()["handles"][0].clone();
    s.execute("arrayrect", &json!({"handles": [h.hex(), line], "rows": 2, "cols": 2, "associative": true})).unwrap();
    let d = s.doc().unwrap();
    assert!(d.entity(h).is_some(), "the proxy stays where it was");
    let unknown_in_blocks = d.blocks.values().flat_map(|b| b.entities.iter()).filter(|e| matches!(e.kind, EntityKind::Unknown(_))).count();
    assert_eq!(unknown_in_blocks, 0);
    assert!(s.log.iter().any(|l| l.contains("can't be arrayed")), "{:?}", s.log);
    // Only the proxy: nothing is arrayed.
    let (mut s, h) = session();
    assert!(s.execute("arrayrect", &json!({"handles": [h.hex()], "rows": 2, "cols": 2, "associative": true})).is_err());
    assert_eq!(s.doc().unwrap().model.len(), 1);
    assert!(s.doc().unwrap().entity(h).is_some());
}

/// Counts the objects of other applications in the written drawing.
fn count_unknown(d: &Drawing, _path: &str) -> Result<Vec<u8>, String> {
    Ok(d.model.iter().filter(|e| matches!(e.kind, EntityKind::Unknown(_))).count().to_string().into_bytes())
}

/// WBLOCK of selected objects neither writes a proxy nor erases it, though `keep` says delete.
#[test]
fn wblock_leaves_a_proxy_in_the_drawing() {
    use draftcraft_engine::cmd::file::{IoHooks, set_io};
    set_io(IoHooks { read: |_, _| Err("no reader in this test".into()), write: count_unknown, plot: None });
    let (d, h) = drawing_with(Some(895));
    let mut s = open(d);
    let line = s.execute("line", &json!({"points": [[0, 0], [10, 0]]})).unwrap()["handles"][0].clone();
    let path = std::env::temp_dir().join(format!("draftcraft-proxy-wblock-{}.dxf", std::process::id()));
    s.execute("wblock", &json!({"path": path.to_string_lossy(), "handles": [h.hex(), line], "keep": "delete"})).unwrap();
    let written = std::fs::read_to_string(&path).unwrap();
    let _ = std::fs::remove_file(&path);
    assert_eq!(written, "0");
    assert!(s.doc().unwrap().entity(h).is_some());
    assert!(s.log.iter().any(|l| l.contains("can't be written to another drawing")), "{:?}", s.log);
}

/// CHPROP, MATCHPROP and LAYMCH leave a proxy alone unless its class's proxy flags allow the
/// change, as AutoCAD does; one whose class allows colour and layer changes takes those.
#[test]
fn property_changes_follow_the_proxy_flags() {
    let (d, h) = drawing_with(Some(0));
    let mut s = open(d);
    let before = s.doc().unwrap().entity(h).map(|e| e.common.clone());
    s.execute("chprop", &json!({"handles": [h.hex()], "color": 1})).unwrap();
    s.execute("chprop", &json!({"handles": [h.hex()], "layer": "PIPES"})).unwrap();
    s.execute("laymch", &json!({"handles": [h.hex()], "layer": "PIPES"})).unwrap();
    let line = s.execute("line", &json!({"points": [[0, 0], [10, 0]]})).unwrap()["handles"][0].clone();
    s.execute("chprop", &json!({"handles": [line.clone()], "color": 3, "layer": "OTHER"})).unwrap();
    s.execute("matchprop", &json!({"source": line, "targets": [h.hex()]})).unwrap();
    assert_eq!(s.doc().unwrap().entity(h).map(|e| e.common.clone()), before);
    assert!(s.log.iter().any(|l| l.contains("can't be changed")), "{:?}", s.log);

    // Colour (4) and layer (8) allowed: those change, transparency still doesn't.
    let (d, h) = drawing_with(Some(4 | 8));
    let mut s = open(d);
    s.execute("chprop", &json!({"handles": [h.hex()], "color": 1, "layer": "PIPES"})).unwrap();
    let c = s.doc().unwrap().entity(h).map(|e| e.common.clone()).unwrap();
    assert_eq!(c.layer, "PIPES");
    assert_eq!(c.color, draftcraft_engine::doc::color::Color::Index(1));
    s.execute("chprop", &json!({"handles": [h.hex()], "transparency": 50})).unwrap();
    assert_eq!(s.doc().unwrap().entity(h).map(|e| e.common.transparency), Some(c.transparency));
    s.execute("chprop", &json!({"handles": [h.hex()], "linetype": "ByBlock"})).unwrap();
    assert_eq!(s.doc().unwrap().entity(h).map(|e| e.common.linetype.clone()), Some(c.linetype));
}
