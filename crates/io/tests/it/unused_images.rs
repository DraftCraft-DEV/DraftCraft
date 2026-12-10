//! Image definitions no image uses survive DWG and DXF. AutoCAD keeps an image's definition
//! after the image is erased, and External References lists it as unreferenced until it is
//! detached; DraftCraft left such definitions out (44 of the corpus's DWG files had one).

use draftcraft_doc::foreign::UnusedImage;
use draftcraft_geom::Vec2;

/// One image using `site.png`, and a definition `survey` of `survey.jpg` no image uses.
const DXF: &str = "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1032\n9\n$HANDSEED\n5\n100\n0\nENDSEC\n\
0\nSECTION\n2\nENTITIES\n\
0\nIMAGE\n5\n40\n100\nAcDbEntity\n8\n0\n100\nAcDbRasterImage\n90\n0\n10\n0.0\n20\n0.0\n30\n0.0\n\
11\n0.01\n21\n0.0\n31\n0.0\n12\n0.0\n22\n0.01\n32\n0.0\n13\n640.0\n23\n480.0\n340\n50\n70\n7\n280\n0\n281\n50\n282\n50\n283\n0\n360\n52\n\
0\nENDSEC\n\
0\nSECTION\n2\nOBJECTS\n\
0\nDICTIONARY\n5\nC\n330\n0\n100\nAcDbDictionary\n281\n1\n3\nACAD_IMAGE_DICT\n350\nD\n\
0\nDICTIONARY\n5\nD\n330\nC\n100\nAcDbDictionary\n281\n1\n3\nsite\n350\n50\n3\nsurvey\n350\n51\n\
0\nIMAGEDEF\n5\n50\n330\nD\n100\nAcDbRasterImageDef\n90\n0\n1\nC:\\images\\site.png\n10\n640.0\n20\n480.0\n11\n1.0\n21\n1.0\n280\n1\n281\n0\n\
0\nIMAGEDEF\n5\n51\n330\nD\n100\nAcDbRasterImageDef\n90\n0\n1\nC:\\images\\survey.jpg\n10\n2048.0\n20\n1536.0\n11\n0.5\n21\n0.5\n280\n1\n281\n2\n\
0\nIMAGEDEF_REACTOR\n5\n52\n330\n40\n100\nAcDbRasterImageDefReactor\n90\n2\n330\n40\n\
0\nENDSEC\n0\nEOF\n";

fn survey() -> UnusedImage {
    UnusedImage {
        name: "survey".into(),
        path: "C:\\images\\survey.jpg".into(),
        size: Vec2::new(2048.0, 1536.0),
        pixel_size: Some(Vec2::new(0.5, 0.5)),
        units: 2,
    }
}

#[test]
fn an_image_definition_no_image_uses_survives_dwg_and_dxf() {
    let d = draftcraft_io::read(DXF.as_bytes(), "i.dxf").unwrap();
    assert_eq!(d.foreign.unused_images, [survey()], "as read");
    for (how, ext) in [("DWG", "x.dwg"), ("DXF", "x.dxf")] {
        let bytes = draftcraft_io::write(&d, ext).unwrap();
        let back = draftcraft_io::read(&bytes, ext).unwrap();
        assert_eq!(back.foreign.unused_images, [survey()], "{how}");
        // The image keeps its own definition.
        let images: Vec<_> = back
            .model
            .iter()
            .filter_map(|e| match &e.kind {
                draftcraft_doc::EntityKind::Image(i) => Some((i.name.clone(), i.path.clone())),
                _ => None,
            })
            .collect();
        assert_eq!(images, [("site".to_string(), "C:\\images\\site.png".to_string())], "{how}");
    }
}

/// A definition whose name an image of the drawing now has is written once, under a name of its
/// own.
#[test]
fn an_unused_definition_never_takes_an_images_name() {
    let mut d = draftcraft_io::read(DXF.as_bytes(), "i.dxf").unwrap();
    std::sync::Arc::make_mut(&mut d.foreign).unused_images = vec![UnusedImage { name: "SITE".into(), ..survey() }];
    let back = draftcraft_io::read(&draftcraft_io::write(&d, "x.dxf").unwrap(), "x.dxf").unwrap();
    assert_eq!(back.foreign.unused_images.len(), 1);
    assert!(back.foreign.unused_images[0].name.eq_ignore_ascii_case("SITE_2"), "{:?}", back.foreign.unused_images);
}

/// The image's IMAGEDEF_REACTOR is written in DWG too, owned by the image, and the definition
/// lists it among its reactors (41 objects of the corpus were left out on a DWG save).
#[test]
fn an_images_definition_reactor_is_written_in_dwg() {
    let d = draftcraft_io::read(DXF.as_bytes(), "i.dxf").unwrap();
    let bytes = draftcraft_io::write(&d, "x.dwg").unwrap();
    let f = draftcraft_dwg::file::DwgFile::open(&bytes).unwrap();
    let objects: Vec<_> = f.objects().collect();
    let image = objects.iter().find(|o| o.type_name == "IMAGE").expect("the image");
    let reactors: Vec<_> = objects.iter().filter(|o| o.type_name == "IMAGEDEF_REACTOR").collect();
    assert_eq!(reactors.len(), 1, "one reactor, for the one image");
    let owner = f.read_object(reactors[0]).unwrap().common_refs().unwrap().owner;
    assert_eq!(owner, image.handle, "owned by the image");
}
