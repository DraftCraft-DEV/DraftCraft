//! AutoLISP's `entmod` keeps an object's extended data (xdata): a routine that changes an object's
//! layer doesn't lose another application's data, as in AutoCAD, which replaces an application's
//! xdata only when the list gives a `-3` group for it.

use draftcraft_engine::Session;
use draftcraft_engine::cmd::file::{EntityCodec, set_entity_codec};
use draftcraft_engine::doc::RawTag;
use serde_json::json;

fn tag(code: i32, value: &str) -> RawTag {
    RawTag { code, value: value.into() }
}

#[test]
fn entmod_keeps_the_xdata_of_applications_the_list_does_not_name() {
    set_entity_codec(EntityCodec { groups: draftcraft_io::entity_groups, entity: draftcraft_io::entity_from_groups });
    let mut s = Session::new();
    s.execute("line", &json!({ "points": [[0, 0], [10, 0]] })).unwrap();
    s.doc_mut().unwrap().ensure_layer("L1");
    let h = s.doc().unwrap().model.iter().last().unwrap().handle;
    let xdata = vec![tag(1001, "PARTDATA"), tag(1000, "S355"), tag(1040, "12.5"), tag(1001, "OTHERAPP"), tag(1070, "7")];
    s.doc_mut().unwrap().modify_entity(h, |e| e.common.xdata = xdata.clone()).unwrap();

    lisp(&mut s, "(setq d (entget (entlast))) (entmod (subst (cons 8 \"L1\") (assoc 8 d) d))");
    let e = s.doc().unwrap().entity(h).unwrap();
    assert_eq!(e.common.layer, "L1", "entmod changed the layer");
    assert_eq!(e.common.xdata, xdata, "and kept the xdata");

    // Changing the geometry keeps it too.
    lisp(&mut s, "(setq d (entget (entlast))) (entmod (subst '(11 20.0 0.0 0.0) (assoc 11 d) d))");
    assert_eq!(s.doc().unwrap().entity(h).unwrap().common.xdata, xdata);
}

/// Run `code` to the end, as a script does; it must not fail.
fn lisp(s: &mut Session, code: &str) {
    match s.lisp_eval(code, false, true, Vec::new()) {
        Ok(Some(Ok(_))) => {}
        other => panic!("{code}: {other:?}"),
    }
}
