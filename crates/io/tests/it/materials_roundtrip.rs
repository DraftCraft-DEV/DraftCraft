//! A drawing's own materials survive DWG and DXF: a MATERIAL with properties of its own (colours,
//! a map from an image file, gloss), the layer that uses it (group 347) and the current material
//! (`$CMATERIAL`). DWG used to read only materials left at AutoCAD's defaults, so a layer's
//! material named nothing and was lost.

use draftcraft_doc::Drawing;

const DXF: &str = "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1021\n9\n$HANDSEED\n5\n100\n9\n$CMATERIAL\n347\n50\n0\nENDSEC\n\
0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n5\n2\n70\n1\n\
0\nLAYER\n5\n40\n100\nAcDbSymbolTableRecord\n100\nAcDbLayerTableRecord\n2\nSTEEL\n70\n0\n62\n5\n6\nContinuous\n370\n-3\n347\n50\n\
0\nENDTAB\n0\nENDSEC\n\
0\nSECTION\n2\nOBJECTS\n\
0\nDICTIONARY\n5\nC\n330\n0\n100\nAcDbDictionary\n281\n1\n3\nACAD_MATERIAL\n350\nD\n\
0\nDICTIONARY\n5\nD\n330\nC\n100\nAcDbDictionary\n281\n1\n3\nPainted steel\n350\n50\n\
0\nMATERIAL\n5\n50\n102\n{ACAD_REACTORS\n330\nD\n102\n}\n330\nD\n100\nAcDbMaterial\n1\nPainted steel\n\
70\n1\n90\n-1026895378\n71\n1\n91\n-1026895378\n42\n0.5\n3\nsteel.png\n73\n1\n44\n0.1\n76\n1\n92\n-1026895378\n\
77\n0\n171\n0\n175\n0\n143\n0.55\n179\n0\n468\n0.1\n94\n0\n\
0\nENDSEC\n0\nEOF\n";

/// The handle of the material named `name`, and its groups.
fn material(d: &Drawing, name: &str) -> (String, Vec<(i32, String)>) {
    let o = d
        .foreign
        .objects
        .iter()
        .find(|o| o.kind == "MATERIAL" && o.tags.iter().any(|t| t.code == 1 && t.value.trim() == name))
        .unwrap_or_else(|| panic!("material {name} kept"));
    let own = o.tags.iter().skip_while(|t| t.code != 100).filter(|t| t.code != 100).map(|t| (t.code, t.value.trim().to_string())).collect();
    (o.handle.hex(), own)
}

fn layer_material(d: &Drawing, layer: &str) -> Option<String> {
    let x = d.foreign.records.get(&("LAYER".to_string(), layer.to_string()))?;
    x.props.iter().find(|t| t.code == 347).map(|t| t.value.trim().to_string())
}

#[test]
fn a_material_its_layer_and_the_current_material_survive_dwg_and_dxf() {
    let d = draftcraft_io::read(DXF.as_bytes(), "m.dxf").unwrap();
    let (h, groups) = material(&d, "Painted steel");
    assert_eq!(layer_material(&d, "STEEL").as_deref(), Some(h.as_str()), "as read");
    for (how, ext) in [("DWG", "x.dwg"), ("DXF", "x.dxf")] {
        let bytes = draftcraft_io::write(&d, ext).unwrap();
        let back = draftcraft_io::read(&bytes, ext).unwrap();
        let (h2, groups2) = material(&back, "Painted steel");
        let values = |g: &[(i32, String)]| g.iter().map(|(c, v)| (*c, v.parse::<f64>().map_or(v.clone(), |f| format!("{f:.6}")))).collect::<Vec<_>>();
        assert_eq!(values(&groups2), values(&groups), "{how}: the material's groups");
        assert_eq!(layer_material(&back, "STEEL").as_deref(), Some(h2.as_str()), "{how}: the layer's material");
        assert_eq!(back.header.str("CMATERIAL", ""), h2, "{how}: the current material");
    }
}

/// A material whose only property of its own is its self-illumination: a real in the integer
/// group 90, which the ambient colour's value also uses (the test sets it to 0.5).
const GLOW: &str = "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1021\n9\n$HANDSEED\n5\n100\n0\nENDSEC\n\
0\nSECTION\n2\nOBJECTS\n\
0\nDICTIONARY\n5\nC\n330\n0\n100\nAcDbDictionary\n281\n1\n3\nACAD_MATERIAL\n350\nD\n\
0\nDICTIONARY\n5\nD\n330\nC\n100\nAcDbDictionary\n281\n1\n3\nGlow\n350\n51\n\
0\nMATERIAL\n5\n51\n102\n{ACAD_REACTORS\n330\nD\n102\n}\n330\nD\n100\nAcDbMaterial\n1\nGlow\n90\n0.5\n\
0\nENDSEC\n0\nEOF\n";

/// The self-illumination of the material named `name`.
fn self_illumination(d: &Drawing, name: &str) -> Vec<f64> {
    material(d, name).1.iter().filter(|(c, _)| *c == 90).map(|(_, v)| v.parse::<f64>().unwrap_or(f64::NAN)).collect()
}

/// The self-illumination survives DWG to DWG, neither taken for the ambient colour's value nor
/// cut to a whole number.
#[test]
fn a_material_s_self_illumination_survives_dwg() {
    let mut d = draftcraft_io::read(GLOW.as_bytes(), "m.dxf").unwrap();
    // As the DWG reader keeps it: the real as text in the integer group.
    let glow = std::sync::Arc::make_mut(&mut d.foreign).objects.iter_mut().find(|o| o.kind == "MATERIAL").unwrap();
    let tag = glow.tags.iter_mut().find(|t| t.code == 90).unwrap();
    tag.value = "0.5".into();
    assert_eq!(self_illumination(&d, "Glow"), [0.5], "as read from a DWG");
    let dwg = draftcraft_io::read(&draftcraft_io::write(&d, "x.dwg").unwrap(), "x.dwg").unwrap();
    assert_eq!(self_illumination(&dwg, "Glow"), [0.5], "DWG to DWG");
    let again = draftcraft_io::read(&draftcraft_io::write(&dwg, "x.dwg").unwrap(), "x.dwg").unwrap();
    assert_eq!(self_illumination(&again, "Glow"), [0.5], "and again");
}
