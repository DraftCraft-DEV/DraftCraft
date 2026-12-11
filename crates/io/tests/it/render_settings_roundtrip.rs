//! The sun, the render presets and the page setups survive DWG and DXF: a SUN owned by the
//! *Active viewport, which names it (group 361); a RAPIDRTRENDERSETTINGS preset; a PLOTSETTINGS
//! page setup whose plot view is a view of the drawing (a name in DXF, a handle in DWG). DWG left
//! all three out.

use draftcraft_doc::Drawing;

const DXF: &str = "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1032\n9\n$HANDSEED\n5\n100\n0\nENDSEC\n\
0\nSECTION\n2\nTABLES\n\
0\nTABLE\n2\nVPORT\n5\n8\n70\n1\n\
0\nVPORT\n5\n30\n330\n8\n100\nAcDbSymbolTableRecord\n100\nAcDbViewportTableRecord\n2\n*Active\n70\n0\n\
10\n0.0\n20\n0.0\n11\n1.0\n21\n1.0\n12\n5.0\n22\n5.0\n40\n10.0\n41\n1.6\n361\n60\n\
0\nENDTAB\n\
0\nTABLE\n2\nVIEW\n5\n6\n70\n1\n\
0\nVIEW\n5\n31\n330\n6\n100\nAcDbSymbolTableRecord\n100\nAcDbViewTableRecord\n2\nDetail A\n70\n0\n\
40\n20.0\n10\n0.0\n20\n0.0\n41\n30.0\n11\n0.0\n21\n0.0\n31\n1.0\n12\n15.0\n22\n10.0\n32\n0.0\n\
0\nENDTAB\n0\nENDSEC\n\
0\nSECTION\n2\nOBJECTS\n\
0\nDICTIONARY\n5\nC\n330\n0\n100\nAcDbDictionary\n281\n1\n3\nACAD_PLOTSETTINGS\n350\nD\n3\nACAD_RENDER_RAPIDRT_SETTINGS\n350\nE\n\
0\nDICTIONARY\n5\nD\n330\nC\n100\nAcDbDictionary\n281\n1\n3\nDetail setup\n350\n50\n\
0\nDICTIONARY\n5\nE\n330\nC\n100\nAcDbDictionary\n281\n1\n3\nDraft\n350\n51\n\
0\nPLOTSETTINGS\n5\n50\n102\n{ACAD_REACTORS\n330\nD\n102\n}\n330\nD\n100\nAcDbPlotSettings\n\
1\nDetail setup\n2\nPlotter.pc3\n4\nLetter\n6\nDetail A\n40\n5.0\n41\n5.0\n42\n5.0\n43\n5.0\n44\n215.9\n45\n279.4\n\
46\n0.0\n47\n0.0\n48\n0.0\n49\n0.0\n140\n0.0\n141\n0.0\n142\n1.0\n143\n48.0\n70\n688\n72\n1\n73\n1\n74\n3\n\
7\nmonochrome.ctb\n75\n0\n147\n0.25\n76\n0\n77\n2\n78\n300\n148\n0.0\n149\n0.0\n\
0\nRAPIDRTRENDERSETTINGS\n5\n51\n102\n{ACAD_REACTORS\n330\nE\n102\n}\n330\nE\n100\nAcDbRenderSettings\n\
90\n2\n1\nDraft\n290\n1\n290\n0\n290\n1\n290\n1\n1\n\n1\nRenders for 10 minutes\n90\n3\n\
100\nAcDbRapidRTRenderSettings\n90\n3\n70\n1\n90\n1\n90\n10\n70\n1\n70\n2\n40\n3.0\n40\n3.0\n290\n1\n\
0\nSUN\n5\n60\n330\n30\n100\nAcDbSun\n90\n1\n290\n0\n63\n7\n421\n16777215\n40\n1.0\n291\n1\n\
91\n2455826\n92\n54000000\n292\n0\n70\n2\n71\n256\n280\n1\n\
0\nENDSEC\n0\nEOF\n";

/// The handle of the one object of type `kind`, and its groups from the first subclass on, real
/// numbers to six places.
fn object(d: &Drawing, kind: &str) -> (String, Vec<(i32, String)>) {
    let mut of = d.foreign.objects.iter().filter(|o| o.kind == kind);
    let o = of.next().unwrap_or_else(|| panic!("{kind} kept"));
    assert!(of.next().is_none(), "one {kind}");
    let groups = o
        .tags
        .iter()
        .skip_while(|t| t.code != 100)
        .map(|t| (t.code, t.value.trim().parse::<f64>().map_or(t.value.trim().to_string(), |f| format!("{f:.6}"))))
        .collect();
    (o.handle.hex(), groups)
}

fn sun_of_active_viewport(d: &Drawing) -> Option<String> {
    let x = d.foreign.records.get(&("VPORT".to_string(), "*ACTIVE".to_string()))?;
    x.props.iter().find(|t| t.code == 361).map(|t| t.value.trim().to_string())
}

#[test]
fn the_sun_render_presets_and_page_setups_survive_dwg_and_dxf() {
    let d = draftcraft_io::read(DXF.as_bytes(), "r.dxf").unwrap();
    let (sun, sun_groups) = object(&d, "SUN");
    assert_eq!(sun_of_active_viewport(&d).as_deref(), Some(sun.as_str()), "as read");
    let (_, preset) = object(&d, "RAPIDRTRENDERSETTINGS");
    let (_, setup) = object(&d, "PLOTSETTINGS");
    assert!(setup.contains(&(6, "Detail A".to_string())), "{setup:?}");
    for (how, ext) in [("DWG", "x.dwg"), ("DXF", "x.dxf")] {
        let bytes = draftcraft_io::write(&d, ext).unwrap();
        let back = draftcraft_io::read(&bytes, ext).unwrap();
        let (sun2, sun_groups2) = object(&back, "SUN");
        assert_eq!(sun_groups2, sun_groups, "{how}: the sun");
        assert_eq!(sun_of_active_viewport(&back).as_deref(), Some(sun2.as_str()), "{how}: the viewport's sun");
        assert_eq!(object(&back, "RAPIDRTRENDERSETTINGS").1, preset, "{how}: the render preset");
        assert_eq!(object(&back, "PLOTSETTINGS").1, setup, "{how}: the page setup and its plot view");
    }
}
