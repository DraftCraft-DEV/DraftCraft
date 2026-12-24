//! Stacked fractions sized by DIMTFAC (`{\H0.75x;\S1/2;}` in the `*D` block's MTEXT) and the
//! DIMTAD values JIS (3) and below (4) survive a save to DWG and to DXF.

use draftcraft_engine::Session;
use draftcraft_engine::doc::{Drawing, EntityKind};
use serde_json::json;

/// The MTEXT contents of every block of `d` (the dimensions' `*D` blocks among them).
fn block_texts(d: &Drawing) -> Vec<String> {
    d.blocks
        .values()
        .flat_map(|b| b.entities.iter())
        .filter_map(|e| match &e.kind {
            EntityKind::MText(m) => Some(m.contents.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn sized_fractions_and_text_placement_survive_dwg_and_dxf() {
    let mut s = Session::new();
    s.execute("dimstyle", &json!({ "name": "Arch", "linearUnit": 4, "decimals": 4, "tolScale": 0.75, "current": true })).unwrap();
    s.execute("dimlinear", &json!({ "p1": [0, 0], "p2": [66.5, 0], "at": [30, 10] })).unwrap();
    s.execute("dimstyle", &json!({ "name": "Jis", "textAbove": 3, "current": false })).unwrap();
    s.execute("dimstyle", &json!({ "name": "Under", "textAbove": 4, "current": false })).unwrap();
    for name in ["a.dwg", "a.dxf"] {
        let bytes = draftcraft_io::write(s.doc().unwrap(), name).unwrap();
        let d = draftcraft_io::read(&bytes, name).unwrap();
        let texts = block_texts(&d);
        assert!(texts.iter().any(|t| t.contains("5'-6{\\H0.75x;\\S1/2;}\"")), "{name}: {texts:?}");
        for (style, tad) in [("Arch", 0), ("Jis", 3), ("Under", 4)] {
            assert_eq!(d.dim_style(style).map(|st| st.text_above), Some(tad), "{name}: {style}");
        }
        // Opened again, the dimension shows the same text from its block as from its style.
        let dm = d.model.iter().find_map(|e| match &e.kind {
            EntityKind::Dimension(dm) => Some(dm.clone()),
            _ => None,
        });
        let dm = dm.unwrap();
        assert!(dm.block.is_some(), "{name}: drawn from its block");
        assert_eq!(draftcraft_render::dimension_in(&d, &dm).mtext, "5'-6{\\H0.75x;\\S1/2;}\"", "{name}");
    }
}
