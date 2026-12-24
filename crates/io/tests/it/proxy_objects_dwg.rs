//! Objects of other applications that aren't entities (ACAD_PROXY_OBJECT) through a DWG file:
//! read from a DWG as the object of their class they are, written back as that object with
//! their fields, owner, references and class, and left out of a file of another format, counted.
//! The drawings are built here, small and synthetic.

use draftcraft_doc::foreign::ForeignObject;
use draftcraft_doc::{Drawing, Handle};
use draftcraft_io::{Version, read, write, write_dwg_own};

fn pairs(text: &str) -> Vec<(String, String)> {
    let lines: Vec<&str> = text.lines().collect();
    lines.chunks(2).filter(|c| c.len() == 2).map(|c| (c[0].trim().to_string(), c[1].trim().to_string())).collect()
}

/// A new drawing's DXF with an object class of another application (PIPEDATA), a dictionary of
/// it in the named object dictionary, and two objects of it whose fields are in AutoCAD 2018's
/// format (group 95): AAA1, whose fields are `fields` (`bits` of them) and which points to
/// AAA2 and to its dictionary; AAA2, with fields that have no text.
fn file_with(fields: &str, bits: usize) -> Vec<u8> {
    let text = String::from_utf8(write(&Drawing::new_metric(), "p.dxf").unwrap()).unwrap();
    let mut pairs = pairs(&text);
    let p = |c: &str, v: &str| (c.to_string(), v.to_string());
    let classes = pairs.iter().position(|q| q.0 == "2" && q.1 == "CLASSES").unwrap() + 1;
    pairs.splice(
        classes..classes,
        [
            p("0", "CLASS"),
            p("1", "PIPEDATA"),
            p("2", "AcSynthPipeData"),
            p("3", "SynthPlant"),
            p("90", "0"),
            p("91", "2"),
            p("280", "0"),
            p("281", "0"),
        ],
    );
    let objects = pairs.iter().position(|q| q.0 == "2" && q.1 == "OBJECTS").unwrap();
    let nod = objects + 1;
    let nod_handle = pairs[nod + 1].1.clone();
    let after = nod + pairs[nod..].iter().position(|q| q.0 == "281").unwrap() + 1;
    pairs.splice(after..after, [p("3", "SYNTH_PIPEDATA"), p("350", "AAA0")]);
    let proxy = |h: &str, data: &str, bits: usize, refs: &[(&str, &str)]| {
        let mut out = vec![
            p("0", "ACAD_PROXY_OBJECT"),
            p("5", h),
            p("102", "{ACAD_REACTORS"),
            p("330", "AAA0"),
            p("102", "}"),
            p("330", "AAA0"),
            p("100", "AcDbProxyObject"),
            p("90", "499"),
            // The class is the file's first, so its number is 500.
            p("91", "500"),
            p("93", &bits.to_string()),
            p("310", data),
        ];
        out.extend(refs.iter().map(|(c, v)| p(c, v)));
        out.extend([p("94", "0"), p("95", "33"), p("70", "0")]);
        out
    };
    let mut objs = vec![
        p("0", "DICTIONARY"),
        p("5", "AAA0"),
        p("330", &nod_handle),
        p("100", "AcDbDictionary"),
        p("281", "1"),
        p("3", "Part"),
        p("350", "AAA1"),
        p("3", "Spec"),
        p("350", "AAA2"),
    ];
    objs.extend(proxy("AAA1", fields, bits, &[("340", "AAA2"), ("330", "AAA0")]));
    objs.extend(proxy("AAA2", "A5C3E0", 20, &[]));
    let end = objects + pairs[objects..].iter().position(|q| q.0 == "0" && q.1 == "ENDSEC").unwrap();
    pairs.splice(end..end, objs);
    pairs.iter().map(|(c, v)| format!("{c}\n{v}\n")).collect::<String>().into_bytes()
}

/// Fields of 20 bits whose last bit (the text flag of an AutoCAD 2007 or later file) is 0.
fn file() -> Vec<u8> {
    file_with("A5C3E0", 20)
}

/// The proxy objects of `d`: the one that points to another (AAA1 in the file) and that other.
fn objects(d: &Drawing) -> (ForeignObject, ForeignObject) {
    let proxies: Vec<&ForeignObject> = d.foreign.objects.iter().filter(|o| o.kind == "ACAD_PROXY_OBJECT").collect();
    assert_eq!(proxies.len(), 2, "{:?}", d.foreign.objects.iter().map(|o| (o.handle, o.kind.clone())).collect::<Vec<_>>());
    let points = |o: &&ForeignObject| o.tags.iter().any(|t| t.code == 340);
    let part = proxies.iter().find(|o| points(o)).copied().cloned().unwrap();
    let spec = proxies.iter().find(|o| !points(o)).copied().cloned().unwrap();
    (part, spec)
}

/// The handle of the dictionary that lists the proxy objects.
fn dictionary(d: &Drawing) -> Handle {
    d.foreign.objects.iter().find(|o| o.kind == "DICTIONARY" && o.tags.iter().any(|t| t.code == 3 && t.value.trim() == "Part")).unwrap().handle
}

fn hex(h: Handle) -> String {
    format!("{:X}", h.0)
}

/// The object's own groups from its subclass marker on, without the class number (renumbered
/// with the classes on save) and the drawing format (the file's, with its maintenance release),
/// its references named by what they refer to in `d`.
fn own(d: &Drawing, o: &ForeignObject) -> Vec<(i32, String)> {
    let (dict, spec) = (hex(dictionary(d)), hex(objects(d).1.handle));
    let from = o.tags.iter().position(|t| t.code == 100 && t.value == "AcDbProxyObject").unwrap();
    o.tags[from..]
        .iter()
        .filter(|t| t.code != 91 && t.code != 95)
        .map(|t| {
            let v = t.value.trim().to_ascii_uppercase();
            let v = match t.code {
                330 | 340 | 350 | 360 if v == dict => "the dictionary".to_string(),
                330 | 340 | 350 | 360 if v == spec => "the other object".to_string(),
                _ => v,
            };
            (t.code, v)
        })
        .collect()
}

/// The owner: the 330 group before the subclass marker, outside the reactors.
fn owner(o: &ForeignObject) -> Option<String> {
    let mut reactors = false;
    for t in &o.tags {
        match (t.code, t.value.trim()) {
            (102, v) => reactors = v.starts_with('{'),
            (100, _) => return None,
            (330, v) if !reactors => return Some(v.to_ascii_uppercase()),
            _ => {}
        }
    }
    None
}

fn class_name(d: &Drawing, o: &ForeignObject) -> String {
    let from = o.tags.iter().position(|t| t.code == 100 && t.value == "AcDbProxyObject").unwrap();
    let n: usize = o.tags[from..].iter().find(|t| t.code == 91).unwrap().value.trim().parse().unwrap();
    d.foreign.class_order.get(n - 500).cloned().unwrap_or_default()
}

fn format(o: &ForeignObject) -> u32 {
    o.tags.iter().find(|t| t.code == 95).unwrap().value.trim().parse().unwrap()
}

/// The data and its size in bits.
fn data(o: &ForeignObject) -> (String, String) {
    let g = |c: i32| o.tags.iter().filter(|t| t.code == c).map(|t| t.value.trim().to_ascii_uppercase()).collect::<String>();
    (g(310), g(93))
}

/// Read as a DWG, an object of the class keeps its fields, owner, references and class, and a
/// DWG written from that DWG keeps them again.
#[test]
fn a_proxy_object_goes_from_dwg_to_dwg_unchanged() {
    let d = read(&file(), "p.dxf").unwrap();
    let (u, _) = objects(&d);
    assert_eq!(class_name(&d, &u), "PIPEDATA");
    let refs = [(340, "the other object".to_string()), (330, "the dictionary".to_string())];
    assert!(refs.iter().all(|r| own(&d, &u).contains(r)), "{:?}", own(&d, &u));
    let (bytes, unwritten) = write_dwg_own(&d, Version::R2018).unwrap();
    assert!(!unwritten.contains_key("ACAD_PROXY_OBJECT"), "{unwritten:?}");
    // Read from a DWG: the object of class PIPEDATA becomes a proxy object again.
    let dwg = read(&bytes, "out.dwg").unwrap();
    assert!(!dwg.read_notes.iter().any(|n| n.contains("PIPEDATA")), "{:?}", dwg.read_notes);
    let (v, spec) = objects(&dwg);
    assert_eq!(class_name(&dwg, &v), "PIPEDATA");
    assert_eq!(class_name(&dwg, &spec), "PIPEDATA");
    assert_eq!(owner(&v), Some(hex(dictionary(&dwg))));
    assert_eq!(owner(&spec), Some(hex(dictionary(&dwg))));
    assert_eq!(own(&dwg, &v), own(&d, &u));
    assert_eq!(data(&v), ("A5C3E0".to_string(), "20".to_string()));
    assert_eq!(format(&v) & 0xFFFF, 33);
    // DWG to DWG.
    let (again, unwritten) = write_dwg_own(&dwg, Version::R2018).unwrap();
    assert!(!unwritten.contains_key("ACAD_PROXY_OBJECT"), "{unwritten:?}");
    let back = read(&again, "again.dwg").unwrap();
    let (w, _) = objects(&back);
    assert_eq!(own(&back, &w), own(&dwg, &v));
    assert_eq!(owner(&w), Some(hex(dictionary(&back))));
    assert_eq!(class_name(&back, &w), "PIPEDATA");
    assert_eq!(format(&w), format(&v));
}

/// Fields in AutoCAD 2018's format can't be written into an AutoCAD 2013 file: the objects are
/// left out of it and counted, and the rest of the drawing is saved.
#[test]
fn a_proxy_object_of_another_format_is_left_out_of_a_dwg_and_counted() {
    let d = read(&file(), "p.dxf").unwrap();
    let (bytes, _) = write_dwg_own(&d, Version::R2018).unwrap();
    let dwg = read(&bytes, "out.dwg").unwrap();
    let (out, unwritten) = write_dwg_own(&dwg, Version::R2013).unwrap();
    assert_eq!(unwritten.get("ACAD_PROXY_OBJECT"), Some(&2), "{unwritten:?}");
    let back = read(&out, "out.dwg").unwrap();
    assert!(back.foreign.objects.iter().all(|o| o.kind != "ACAD_PROXY_OBJECT"));
}

/// Fields of an AutoCAD 2007 or later file whose object has text: 8 bits of it, its size (an RS,
/// 8) and the flag 1 that says it is there. Through a DWG and back, the fields keep that tail.
#[test]
fn a_proxy_object_keeps_its_text_tail_through_dwg() {
    // AB | 08 00 | 1, 25 bits.
    let d = read(&file_with("AB080080", 25), "p.dxf").unwrap();
    let (u, _) = objects(&d);
    assert_eq!(data(&u), ("AB080080".to_string(), "25".to_string()));
    let (bytes, unwritten) = write_dwg_own(&d, Version::R2018).unwrap();
    assert!(!unwritten.contains_key("ACAD_PROXY_OBJECT"), "{unwritten:?}");
    let dwg = read(&bytes, "out.dwg").unwrap();
    let (v, _) = objects(&dwg);
    assert_eq!(data(&v), data(&u));
    assert_eq!(own(&dwg, &v), own(&d, &u));
    let (again, _) = write_dwg_own(&dwg, Version::R2018).unwrap();
    let back = read(&again, "again.dwg").unwrap();
    let (w, _) = objects(&back);
    assert_eq!(data(&w), data(&u));
    assert_eq!(own(&back, &w), own(&dwg, &v));
}
