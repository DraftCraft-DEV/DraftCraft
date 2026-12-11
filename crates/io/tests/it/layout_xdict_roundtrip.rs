//! A layout's extension dictionary survives DXF and DWG. A layout is an object, not a table
//! record, so both readers dropped what other programs keep there (3 files of the corpus keep a
//! page setup in it).

use draftcraft_doc::Drawing;

/// Lines of a DXF file as (code, value) pairs.
fn pairs(text: &str) -> Vec<(String, String)> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    lines.chunks(2).filter_map(|c| Some((c.first()?.to_string(), c.get(1)?.to_string()))).collect()
}

fn join(p: &[(String, String)]) -> String {
    p.iter().map(|(c, v)| format!("{c}\n{v}\n")).collect()
}

/// A new drawing saved as DXF, with an extension dictionary (and an XRECORD in it) added to the
/// layout `Layout1`. The added handles are above every handle the drawing has; the reader
/// raises the seed past them.
fn fixture() -> String {
    let text = String::from_utf8(draftcraft_io::write(&Drawing::new_imperial(), "x.dxf").unwrap()).unwrap();
    let mut p = pairs(&text);
    // The layout's handle, by its name after AcDbLayout.
    let mut layout = None;
    let mut start = 0;
    for (i, (c, v)) in p.iter().enumerate() {
        if c == "0" {
            start = i;
        }
        if c == "1" && v == "Layout1" && p.get(start).is_some_and(|r| r.1 == "LAYOUT") {
            layout = p.get(start + 1).map(|h| h.1.clone());
        }
    }
    let layout = layout.expect("Layout1");
    let xd = |h: &str| [("102", "{ACAD_XDICTIONARY"), ("360", h), ("102", "}")].map(|(c, v)| (c.to_string(), v.to_string()));
    let at = p.iter().position(|(c, v)| c == "5" && *v == layout).unwrap();
    p.splice(at + 1..at + 1, xd("2000"));
    let objects = format!(
        "0\nDICTIONARY\n5\n2000\n330\n{layout}\n100\nAcDbDictionary\n280\n1\n281\n1\n3\nACME_LAYOUT\n360\n2001\n\
0\nXRECORD\n5\n2001\n330\n2000\n100\nAcDbXrecord\n280\n1\n1\nlayout-data\n"
    );
    let mut s = join(&p);
    let end = s.rfind("0\nENDSEC").unwrap();
    s.insert_str(end, &objects);
    s
}

/// The text of the XRECORD the layout `Layout1`'s extension dictionary holds under ACME_LAYOUT.
fn layout_data(text: &str) -> Option<String> {
    let p = pairs(text);
    let mut start = 0;
    let mut xdict = None;
    for (i, (c, v)) in p.iter().enumerate() {
        if c == "0" {
            start = i;
        }
        if c == "1" && v == "Layout1" && p.get(start).is_some_and(|r| r.1 == "LAYOUT") {
            let rec = p.get(start..i)?;
            xdict = rec.iter().position(|r| r.1 == "{ACAD_XDICTIONARY").and_then(|k| rec.get(k + 1)).map(|r| r.1.clone());
        }
    }
    let xdict = xdict?;
    let record = |h: &str| {
        let i = p.iter().position(|(c, v)| c == "5" && v == h)?;
        let end = p.get(i..)?.iter().position(|(c, _)| c == "0").map_or(p.len(), |e| i + e);
        p.get(i..end).map(<[_]>::to_vec)
    };
    let dict = record(&xdict)?;
    let entry = dict.iter().position(|r| r.1 == "ACME_LAYOUT").and_then(|k| dict.get(k + 1))?.1.clone();
    record(&entry)?.iter().find(|(c, _)| c == "1").map(|r| r.1.clone())
}

#[test]
fn a_layouts_extension_dictionary_survives_dxf_and_dwg() {
    let src = fixture();
    assert_eq!(layout_data(&src).as_deref(), Some("layout-data"), "the fixture");
    let d = draftcraft_io::read(src.as_bytes(), "x.dxf").unwrap();
    let dxf = |d: &Drawing| String::from_utf8(draftcraft_io::write(d, "x.dxf").unwrap()).unwrap();
    let via_dwg = |d: &Drawing| draftcraft_io::read(&draftcraft_io::write(d, "x.dwg").unwrap(), "x.dwg").unwrap();
    assert_eq!(layout_data(&dxf(&d)).as_deref(), Some("layout-data"), "DXF");
    let once = via_dwg(&d);
    assert_eq!(layout_data(&dxf(&once)).as_deref(), Some("layout-data"), "DWG");
    assert_eq!(layout_data(&dxf(&via_dwg(&once))).as_deref(), Some("layout-data"), "DWG saved twice");
}
