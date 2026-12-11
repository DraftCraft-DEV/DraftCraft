//! Fields survive DWG and DXF: an MTEXT's field (`ACAD_FIELD` in its extension dictionary) and
//! the field it holds, whose data are a date, a number and a text, and the drawing's field list
//! (`ACAD_FIELDLIST`). DWG left fields and the list out, and a DXF's were lost when it was saved
//! as DWG. The list names a field the drawing does not have: it is written without it.

use draftcraft_doc::Drawing;

const DXF: &str = "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1032\n9\n$HANDSEED\n5\n100\n0\nENDSEC\n\
0\nSECTION\n2\nENTITIES\n\
0\nMTEXT\n5\n40\n102\n{ACAD_XDICTIONARY\n360\n41\n102\n}\n100\nAcDbEntity\n8\n0\n100\nAcDbMText\n\
10\n0.0\n20\n0.0\n30\n0.0\n40\n2.5\n41\n0.0\n71\n1\n72\n5\n1\nSHEET Model\n\
0\nENDSEC\n\
0\nSECTION\n2\nOBJECTS\n\
0\nDICTIONARY\n5\nC\n330\n0\n100\nAcDbDictionary\n281\n1\n3\nACAD_FIELDLIST\n350\nD\n\
0\nFIELDLIST\n5\nD\n102\n{ACAD_REACTORS\n330\nC\n102\n}\n330\nC\n100\nAcDbIdSet\n90\n3\n330\n43\n330\n44\n330\n99\n\
100\nAcDbFieldList\n\
0\nDICTIONARY\n5\n41\n330\n40\n100\nAcDbDictionary\n280\n1\n281\n1\n3\nACAD_FIELD\n360\n42\n\
0\nDICTIONARY\n5\n42\n330\n41\n100\nAcDbDictionary\n280\n1\n281\n1\n3\nTEXT\n360\n43\n\
0\nFIELD\n5\n43\n330\n42\n100\nAcDbField\n1\n_text\n2\nSHEET %<\\_FldIdx 0>%\n90\n1\n360\n44\n97\n0\n\
91\n63\n92\n0\n94\n13\n95\n2\n96\n0\n300\n\n93\n0\n\
7\nACFD_FIELD_VALUE\n93\n3\n90\n0\n91\n0\n94\n0\n300\n\n302\n\n304\nACVALUE_END\n301\n\n98\n0\n\
0\nFIELD\n5\n44\n330\n43\n100\nAcDbField\n1\nAcVar\n2\n\\AcVar ctab\n90\n0\n97\n0\n\
91\n63\n92\n0\n94\n59\n95\n2\n96\n0\n300\n\n93\n3\n\
6\nStamp\n93\n0\n90\n8\n92\n8\n310\n0011223344556677\n94\n0\n300\n\n302\n\n304\nACVALUE_END\n\
6\nScale\n93\n4\n90\n2\n140\n0.5\n94\n1\n300\n%lu2\n302\n0.5\n304\nACVALUE_END\n\
6\nVariable\n93\n4\n90\n4\n1\nctab\n94\n0\n300\n\n302\nctab\n304\nACVALUE_END\n\
7\nACFD_FIELD_VALUE\n93\n4\n90\n4\n1\nModel\n94\n12\n300\n\n302\nModel\n304\nACVALUE_END\n301\nModel\n98\n5\n\
0\nENDSEC\n0\nEOF\n";

/// Whether DXF group `code` holds a handle.
fn is_handle(code: i32) -> bool {
    matches!(code, 320..=369)
}

/// The kept objects of type `kind`: each one's handle and groups from the first subclass on, real
/// numbers to six places, text in capitals, the handles left out.
fn objects(d: &Drawing, kind: &str) -> Vec<(String, Vec<(i32, String)>)> {
    d.foreign
        .objects
        .iter()
        .filter(|o| o.kind == kind)
        .map(|o| {
            let groups = o
                .tags
                .iter()
                .skip_while(|t| t.code != 100)
                .filter(|t| !is_handle(t.code))
                .map(|t| (t.code, t.value.trim().parse::<f64>().map_or(t.value.trim().to_ascii_uppercase(), |f| format!("{f:.6}"))))
                .collect();
            (o.handle.hex(), groups)
        })
        .collect()
}

/// The values of group `code` of the kept object `handle`.
fn group(d: &Drawing, handle: &str, code: i32) -> Vec<String> {
    let o = d.foreign.objects.iter().find(|o| o.handle.hex() == handle);
    o.map(|o| o.tags.iter().filter(|t| t.code == code).map(|t| t.value.trim().to_string()).collect()).unwrap_or_default()
}

/// The fields, the one holding the other first: its handle and groups, then the other's.
fn fields(d: &Drawing) -> [(String, Vec<(i32, String)>); 2] {
    let mut f = objects(d, "FIELD");
    assert_eq!(f.len(), 2, "two fields");
    f.sort_by_key(|(_, g)| !g.contains(&(1, "_TEXT".to_string())));
    let [a, b]: [_; 2] = f.try_into().unwrap();
    [a, b]
}

#[test]
fn fields_and_the_field_list_survive_dwg_and_dxf() {
    let d = draftcraft_io::read(DXF.as_bytes(), "f.dxf").unwrap();
    let [(text, text_groups), (var, var_groups)] = fields(&d);
    assert_eq!(group(&d, &text, 360), std::slice::from_ref(&var), "as read");
    for (how, ext) in [("DWG", "x.dwg"), ("DXF", "x.dxf")] {
        let bytes = draftcraft_io::write(&d, ext).unwrap();
        let back = draftcraft_io::read(&bytes, ext).unwrap();
        let [(text2, text_groups2), (var2, var_groups2)] = fields(&back);
        assert_eq!(text_groups2, text_groups, "{how}: the MTEXT's field");
        assert_eq!(var_groups2, var_groups, "{how}: the field it holds");
        assert_eq!(group(&back, &text2, 360), std::slice::from_ref(&var2), "{how}: the field holds the other");
        let list = objects(&back, "FIELDLIST");
        assert_eq!(list.len(), 1, "{how}: the field list");
        let mut listed = group(&back, &list[0].0, 330);
        listed.retain(|h| *h == text2 || *h == var2);
        assert_eq!(listed.len(), 2, "{how}: the list names both fields");
        assert!(list[0].1.contains(&(90, "2.000000".to_string())), "{how}: and nothing else: {:?}", list[0].1);
        // The MTEXT's extension dictionary still leads to its field.
        let field_dict = objects(&back, "DICTIONARY").into_iter().find(|(h, _)| group(&back, h, 3) == ["TEXT"]);
        let (dict, _) = field_dict.unwrap_or_else(|| panic!("{how}: the ACAD_FIELD dictionary"));
        assert_eq!(group(&back, &dict, 360), std::slice::from_ref(&text2), "{how}: the dictionary names the field");
    }
}

/// The DWG of `d` in `version`, read back.
fn dwg_in(d: &Drawing, version: draftcraft_io::Version) -> Drawing {
    let opts = draftcraft_io::SaveOptions { version: Some(version), binary: false };
    let bytes = draftcraft_io::write_with(d, "x.dwg", &opts).unwrap();
    draftcraft_io::read(&bytes, "x.dwg").unwrap()
}

/// The values of the groups `codes` of a field, in order.
fn some(groups: &[(i32, String)], codes: &[i32]) -> Vec<(i32, String)> {
    groups.iter().filter(|(c, _)| codes.contains(c)).cloned().collect()
}

/// A drawing of 2018 saved as a DWG of 2004 or 2000, which have no value flags: the MTEXT's field,
/// whose value has no data (flags 3), gets the empty data of its type, so that its value text and
/// what follows read back in their place.
#[test]
fn fields_of_2018_survive_a_dwg_of_2004_and_2000() {
    // A value text the misread would take apart.
    let dxf = DXF.replace("304\nACVALUE_END\n301\n\n98\n0\n", "304\nACVALUE_END\n301\nSHEET Model\n98\n11\n");
    let d = draftcraft_io::read(dxf.as_bytes(), "f.dxf").unwrap();
    let d = dwg_in(&d, draftcraft_io::Version::R2018);
    let [(_, text_groups), (_, var_groups)] = fields(&d);
    let kept = [1, 2, 6, 140, 301, 98];
    assert!(text_groups.contains(&(301, "SHEET MODEL".to_string())), "{text_groups:?}");
    for version in [draftcraft_io::Version::R2004, draftcraft_io::Version::R2000] {
        let back = dwg_in(&d, version);
        let [(text2, text_groups2), (var2, var_groups2)] = fields(&back);
        assert_eq!(some(&text_groups2, &kept), some(&text_groups, &kept), "{version:?}: the MTEXT's field");
        assert_eq!(some(&var_groups2, &kept), some(&var_groups, &kept), "{version:?}: the field it holds");
        assert_eq!(group(&back, &text2, 360), std::slice::from_ref(&var2), "{version:?}: the field holds the other");
        // And back to 2018, as it was.
        let again = dwg_in(&back, draftcraft_io::Version::R2018);
        let [(_, text_groups3), _] = fields(&again);
        assert_eq!(some(&text_groups3, &kept), some(&text_groups, &kept), "{version:?} and back");
    }
}

/// A field the DWG writer cannot write (a value of a type it has no data for) is left out of the
/// DWG, and so is its place in the field list and in the field that holds it: the file names no
/// object it does not have.
#[test]
fn a_field_the_dwg_writer_leaves_out_is_not_named_by_the_list_or_its_holder() {
    let refused = DXF.replace("7\nACFD_FIELD_VALUE\n93\n4\n90\n4\n1\nModel\n", "7\nACFD_FIELD_VALUE\n93\n4\n90\n16\n");
    assert_ne!(refused, DXF);
    let d = draftcraft_io::read(refused.as_bytes(), "f.dxf").unwrap();
    assert_eq!(objects(&d, "FIELD").len(), 2, "both fields as read");
    let bytes = draftcraft_io::write(&d, "x.dwg").unwrap();
    let back = draftcraft_io::read(&bytes, "x.dwg").unwrap();
    let fields = objects(&back, "FIELD");
    assert_eq!(fields.len(), 1, "the field written: {fields:?}");
    let (text, groups) = &fields[0];
    assert!(groups.contains(&(1, "_TEXT".to_string())), "{groups:?}");
    assert_eq!(group(&back, text, 360), Vec::<String>::new(), "the field holds no field the file does not have");
    assert_eq!(group(&back, text, 90).first().map(String::as_str), Some("0"), "{groups:?}");
    let list = objects(&back, "FIELDLIST");
    assert_eq!(list.len(), 1, "the field list");
    let o = back.foreign.objects.iter().find(|o| o.kind == "FIELDLIST").unwrap();
    let listed: Vec<String> = o.tags.iter().skip_while(|t| t.code != 100).filter(|t| t.code == 330).map(|t| t.value.trim().to_string()).collect();
    assert_eq!(listed, vec![text.clone()], "the list names the field written alone");
    assert!(list[0].1.contains(&(90, "1.000000".to_string())), "{:?}", list[0].1);
}
