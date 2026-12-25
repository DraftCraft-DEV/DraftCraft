//! What the in-place text editor writes survives DXF and DWG: an attachment other than top left
//! (group 71), line spacing (44, 73), static and dynamic columns (75…), a background mask (90, 63,
//! 45), and in the contents a lettered list with its indents and tab, distributed and spaced
//! paragraphs (`\pxi-3,l3,t3;`, `qd`, `b`, `a`), a shape font (`\F`), ByLayer and ByBlock colours
//! (`\C256;`, `\C0;`), a column break (`\N`), a non-breaking space (`\~`) and a private use
//! symbol (`\U+E100`).

use draftcraft_color::Color;
use draftcraft_doc::{Common, Drawing, EntityKind, MText, MTextBackground, MTextColumnType, MTextColumns, Space};
use draftcraft_geom::Vec3;
use draftcraft_io::{SaveOptions, Version, read, read_dxf, write_dxf, write_with};

const CONTENTS: &str = "\\pxi-3,l3,t3;a.\tone\\Pb.\ttwo\\P\\pxi0,l0,b0.5,a1,qd;{\\Fromans.shx;shape}{\\C256;layer}{\\C0;block}\\Nnext\\~col\\U+E100";

fn editor_mtext(columns: MTextColumns) -> MText {
    MText {
        insert: Vec3::new(5.0, 6.0, 0.0),
        height: 2.5,
        width: 40.0,
        attach: 5,
        rotation: 0.0,
        style: "Standard".into(),
        contents: CONTENTS.into(),
        line_spacing: 1.5,
        line_spacing_exact: true,
        columns: Some(columns),
        background: Some(MTextBackground { mask: 1, color: Some(Color::Index(2)), scale: 1.25 }),
    }
}

fn first_mtext(d: &Drawing) -> MText {
    d.model
        .iter()
        .find_map(|e| match &e.kind {
            EntityKind::MText(m) => Some(m.clone()),
            _ => None,
        })
        .expect("an MTEXT")
}

fn columns() -> [MTextColumns; 2] {
    [
        MTextColumns { kind: MTextColumnType::Static, count: 2, gutter: 12.5, height: 20.0, ..Default::default() },
        MTextColumns { kind: MTextColumnType::Dynamic, count: 2, gutter: 12.5, height: 15.0, auto_height: true, ..Default::default() },
    ]
}

#[test]
fn the_editors_codes_and_groups_survive_dxf() {
    for c in columns() {
        let t = editor_mtext(c);
        let mut d = Drawing::new_metric();
        d.add(&Space::Model, Common::default(), EntityKind::MText(t.clone())).unwrap();
        let back = first_mtext(&read_dxf(write_dxf(&d).as_bytes()).unwrap());
        assert_eq!(back, t);
    }
}

/// A DWG of AutoCAD 2007 on stores the text in Unicode: the private use symbol reads back as the
/// character itself, which the editor writes back as its code. DraftCraft stores columns in a DWG
/// of AutoCAD 2018 on; an older one keeps the rest, the rotation included (its group 50 is not
/// taken from the columns' count).
#[test]
fn the_editors_codes_and_groups_survive_dwg() {
    for version in [Version::R2007, Version::R2018] {
        for c in columns() {
            let t = editor_mtext(c);
            let mut d = Drawing::new_metric();
            d.add(&Space::Model, Common::default(), EntityKind::MText(t.clone())).unwrap();
            let bytes = write_with(&d, "t.dwg", &SaveOptions { version: Some(version), binary: false }).unwrap();
            let mut back = first_mtext(&read(&bytes, "t.dwg").unwrap_or_else(|e| panic!("{version:?}: {e}")));
            back.contents = back.contents.replace('\u{E100}', "\\U+E100");
            let mut want = t;
            if version < Version::R2018 {
                want.columns = None;
            }
            // Dynamic columns of automatic height store no count in a DWG: it follows from the
            // text's extents when it is read.
            if let (Some(w), Some(b)) = (want.columns.as_mut(), back.columns.as_ref())
                && w.kind == MTextColumnType::Dynamic
                && w.auto_height
            {
                assert!(b.count >= 1, "{version:?}");
                w.count = b.count;
            }
            assert_eq!(back, want, "{version:?}");
        }
    }
}
