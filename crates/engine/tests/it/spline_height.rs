//! Splines and conics have a height, as circles and polylines do: they move along Z (#237) and
//! keep it through edits.

use draftcraft_engine::Session;
use draftcraft_engine::doc::{Drawing, EntityKind, Handle, Space};
use serde_json::{Value, json};

fn session() -> Session {
    let mut s = Session::empty();
    s.open_drawing(Drawing::new_metric(), "Spline height", None);
    s
}

fn add(s: &mut Session, cmd: &str, p: Value) -> Handle {
    let r = s.execute(cmd, &p).unwrap();
    Handle::parse_hex(r["handle"].as_str().unwrap()).unwrap()
}

fn height(s: &Session, h: Handle) -> f64 {
    match &s.doc().unwrap().entity(h).unwrap().kind {
        EntityKind::Spline(sp) => sp.elevation,
        k => panic!("{k:?}"),
    }
}

fn curves(s: &mut Session) -> Vec<Handle> {
    vec![
        add(s, "spline", json!({"fit": [[0, 0], [4, 3], [8, -1], [12, 2]]})),
        add(s, "spline", json!({"fit": [[20, 0], [24, 3], [28, 0], [24, -3]], "closed": true})),
        add(s, "conic", json!({"start": [0, 20], "end": [10, 20], "apex": [5, 28], "rho": 0.6})),
    ]
}

#[test]
fn a_spline_and_a_conic_move_along_z_and_back() {
    let mut s = session();
    for h in curves(&mut s) {
        let plan = |s: &Session| match &s.doc().unwrap().entity(h).unwrap().kind {
            EntityKind::Spline(sp) => sp.control.clone(),
            k => panic!("{k:?}"),
        };
        let before = plan(&s);
        // What the gizmo runs.
        let r = s.execute("3dmove", &json!({"handles": [h.hex()], "delta": [0, 0, 7.5]})).unwrap();
        assert_eq!(r["left"], json!(0));
        assert_eq!((height(&s, h), plan(&s)), (7.5, before));
        // Where the gizmo and the 3D view put it.
        #[cfg(feature = "solids")]
        assert!((s.middle3d(&[h]).unwrap().z - 7.5).abs() < 1e-9);
        s.execute("3dmove", &json!({"handles": [h.hex()], "delta": [1, 0, -10]})).unwrap();
        assert_eq!(height(&s, h), -2.5);
        s.undo().unwrap();
        assert_eq!(height(&s, h), 7.5);
        // 3DSCALE about the origin, and FLATTEN.
        s.execute("3dscale", &json!({"handles": [h.hex()], "base": [0, 0, 0], "factor": 2})).unwrap();
        assert_eq!(height(&s, h), 15.0);
        s.execute("flatten", &json!({"handles": [h.hex()]})).unwrap();
        assert_eq!(height(&s, h), 0.0);
    }
}

#[test]
fn edits_keep_the_height() {
    let all = |s: &Session| -> Vec<f64> {
        let d = s.doc().unwrap();
        d.space(&Space::Model).unwrap().iter().filter_map(|e| if let EntityKind::Spline(sp) = &e.kind { Some(sp.elevation) } else { None }).collect()
    };
    let raised = || {
        let mut s = session();
        let h = add(&mut s, "spline", json!({"fit": [[0, 0], [4, 3], [8, -1], [12, 2]]}));
        s.execute("3dmove", &json!({"handles": [h.hex()], "delta": [0, 0, 5]})).unwrap();
        (s, h)
    };
    // TRIM leaves two pieces, BREAK too.
    let (mut s, h) = raised();
    for x in [5, 7] {
        s.execute("line", &json!({"points": [[x, -10], [x, 10]]})).unwrap();
    }
    s.execute("trim", &json!({"handle": h.hex(), "pick": [6, 1]})).unwrap();
    assert_eq!(all(&s), [5.0, 5.0]);
    let (mut s, h) = raised();
    s.execute("offset", &json!({"handle": h.hex(), "distance": 1, "side": [4, 10]})).unwrap();
    assert_eq!(all(&s), [5.0, 5.0]);
    for option in [
        json!({"option": "close"}),
        json!({"option": "reverse"}),
        json!({"option": "purge"}),
        json!({"option": "elevate", "order": 6}),
        json!({"option": "fitmove", "index": 1, "to": [4, 5]}),
        json!({"option": "tolerance", "tolerance": 0.1}),
    ] {
        let (mut s, h) = raised();
        let mut p = option.clone();
        p["handle"] = json!(h.hex());
        s.execute("splinedit", &p).unwrap();
        assert_eq!(all(&s), [5.0], "{option}");
    }
    let (mut s, h) = raised();
    s.execute("splinedit", &json!({"handle": h.hex(), "option": "polyline"})).unwrap();
    assert!(matches!(&s.doc().unwrap().entity(h).unwrap().kind, EntityKind::LwPolyline(p) if p.elevation == 5.0));
}
