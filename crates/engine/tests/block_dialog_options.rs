//! The Block Definition and Write Block dialogs' options (cat-tax's feedback on 2.2.3), through
//! the BLOCK and WBLOCK commands' JSON forms the dialogs run.

use draftcraft_engine::Session;
use draftcraft_engine::cmd::file::{IoHooks, set_io};
use draftcraft_engine::doc::{Drawing, EntityKind};
use serde_json::json;

fn circle(s: &mut Session, x: f64) -> String {
    s.execute("circle", &json!({"center": [x, 0], "radius": 1})).unwrap()["handle"].as_str().unwrap().to_string()
}

#[test]
fn block_takes_its_behaviour_units_and_hyperlink() {
    let mut s = Session::new();
    let h = circle(&mut s, 0.0);
    let r = s
        .execute(
            "block",
            &json!({"name": "Bolt", "base": [0, 0], "handles": [h], "explodable": false, "scaleUniformly": true, "units": 4, "hyperlink": "https://example.com/bolt"}),
        )
        .unwrap();
    let d = s.doc().unwrap();
    let b = d.block("Bolt").unwrap();
    assert!(!b.explodable && b.scale_uniformly);
    assert_eq!(b.units, 4);
    // The selection became a reference that carries the hyperlink.
    let ins = draftcraft_engine::doc::Handle::parse_hex(r["insert"].as_str().unwrap()).unwrap();
    let xd = &d.entity(ins).unwrap().common.xdata;
    assert!(xd.iter().any(|t| t.value == "PE_URL") && xd.iter().any(|t| t.value == "https://example.com/bolt"));
    assert!(s.execute("block", &json!({"name": "X", "base": [0, 0], "handles": [], "units": 99})).is_err());
    // DXF holds 255 bytes in one extended-data string: a longer hyperlink is refused, not written
    // as an invalid group.
    let long = format!("https://example.com/{}", "a".repeat(300));
    let c = circle(&mut s, 30.0);
    assert!(s.execute("block", &json!({"name": "Long", "base": [0, 0], "handles": [c], "hyperlink": long})).is_err());
    let fits = format!("https://example.com/{}", "a".repeat(200));
    assert!(s.execute("block", &json!({"name": "Fits", "base": [0, 0], "handles": [c], "hyperlink": fits})).is_ok());
}

#[test]
fn a_block_that_scales_uniformly_is_inserted_with_one_scale() {
    let mut s = Session::new();
    let h = circle(&mut s, 0.0);
    s.execute("block", &json!({"name": "Even", "base": [0, 0], "handles": [h], "scaleUniformly": true})).unwrap();
    let r = s.execute("insert", &json!({"name": "Even", "at": [10, 10], "scale": [2, 5]})).unwrap();
    let ins = draftcraft_engine::doc::Handle::parse_hex(r["handle"].as_str().unwrap()).unwrap();
    let EntityKind::Insert(i) = &s.doc().unwrap().entity(ins).unwrap().kind else { panic!("not an insert") };
    assert_eq!((i.scale.x, i.scale.y), (2.0, 2.0));
}

/// Typed INSERT keeps a uniformly scaling block uniform too, whatever Y factor is typed.
#[test]
fn a_typed_insert_of_a_uniform_block_takes_one_scale() {
    let mut s = Session::new();
    let h = circle(&mut s, 0.0);
    s.execute("block", &json!({"name": "Even", "base": [0, 0], "handles": [h], "scaleUniformly": true})).unwrap();
    for line in ["insert", "Even", "10,10", "2", "5", "0"] {
        s.cmdline(line).unwrap();
    }
    assert!(s.running.is_none());
    let d = s.doc().unwrap();
    // The newest reference (BLOCK turned the circle into one at scale 1 first).
    let i = d.model.iter().filter_map(|e| match &e.kind {
        EntityKind::Insert(i) if i.block == "Even" => Some(i.clone()),
        _ => None,
    });
    let i = i.last().expect("the block is inserted");
    assert_eq!((i.scale.x, i.scale.y), (2.0, 2.0));
}

/// Writes the number of model-space objects, so the test can see what was written.
fn write(d: &Drawing, _path: &str) -> Result<Vec<u8>, String> {
    Ok(d.model.len().to_string().into_bytes())
}

#[test]
fn wblock_writes_the_whole_drawing_and_can_delete_what_it_wrote() {
    set_io(IoHooks { read: |_, _| Err("no reader in this test".into()), write, plot: None });
    let mut s = Session::new();
    let a = circle(&mut s, 0.0);
    circle(&mut s, 10.0);
    let path = std::env::temp_dir().join(format!("draftcraft-wblock-dialog-{}.dxf", std::process::id()));
    let path = path.to_string_lossy().to_string();
    s.execute("wblock", &json!({"path": path, "whole": true})).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "2");
    s.execute("wblock", &json!({"path": path, "handles": [a.clone()], "keep": "retain"})).unwrap();
    assert_eq!(s.doc().unwrap().model.len(), 2, "Retain keeps the objects");
    s.execute("wblock", &json!({"path": path, "handles": [a], "keep": "delete"})).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "1");
    assert_eq!(s.doc().unwrap().model.len(), 1, "Delete from drawing erases them");
    assert!(s.execute("wblock", &json!({"path": path, "whole": true, "keep": "convert"})).is_err());
    let _ = std::fs::remove_file(&path);
}
