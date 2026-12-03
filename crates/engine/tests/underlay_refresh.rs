//! PDF underlays re-render to stay sharp at zoom, and keep the higher resolution once loaded.

use draftcraft_engine::cmd::file::{PdfHooks, base64_encode, set_pdf_hooks};
use draftcraft_engine::cmd::underlay::UNDERLAY_MAX_DPI;
use draftcraft_engine::{Session, doc::Space};
use serde_json::json;

fn sample_pdf_bytes() -> Vec<u8> {
    use draftcraft_doc::{Common, Drawing, EntityKind, Line};
    use draftcraft_geom::Vec3;
    use draftcraft_io::{PdfOptions, pdf};
    // A tiny drawing with one segment; device-independent.
    let mut d = Drawing::new_metric();
    d.add(&Space::Model, Common::default(), EntityKind::Line(Line { a: Vec3::new(0.0, 0.0, 0.0), b: Vec3::new(100.0, 0.0, 0.0) })).unwrap();
    pdf(&d, &Space::Model, &PdfOptions::default()).unwrap()
}

#[test]
fn refresh_upsamples_on_demand_and_never_downsamples() {
    // Install real PDF hooks.
    set_pdf_hooks(PdfHooks {
        pages: |b| draftcraft_io::pdf_read::pages(b).map_err(|e| e.to_string()),
        rasterize: |b, i, d| draftcraft_io::pdf_read::rasterize(b, i, d).map_err(|e| e.to_string()),
        rasterize_region: |b, i, ppp, r| draftcraft_io::pdf_read::rasterize_region(b, i, ppp, r).map_err(|e| e.to_string()),
        import: |b, i, v, f, t| {
            let opts = draftcraft_io::pdf_read::ImportOptions { vectors: v, fills: f, text: t };
            let (shapes, notes) = draftcraft_io::pdf_read::import(b, i, opts).map_err(|e| e.to_string())?;
            Ok((shapes, notes.images, notes.truncated))
        },
    });
    let mut s = Session::new();
    // Attach page 1 at default scale with bytes handed over.
    let data = base64_encode(&sample_pdf_bytes());
    let r = s.execute("pdfattach", &json!({ "path": "in-memory.pdf", "data": data })).unwrap();
    assert_eq!(r["page"], 1);
    // Raster key includes the page.
    let key = format!("{}#page={}", r["path"].as_str().unwrap(), r["page"].as_i64().unwrap());
    let (w_pt, _h_pt) = {
        let d = s.doc().unwrap();
        let img =
            d.model.iter().find_map(|e| if let draftcraft_engine::doc::EntityKind::Image(i) = &e.kind { Some(i.clone()) } else { None }).unwrap();
        (img.size.x, img.size.y)
    };
    // A high zoom: request near the cap; image must grow (or already be at least that big).
    let want_dpi = UNDERLAY_MAX_DPI;
    s.execute("pdfunderlay.refresh", &json!({ "pxPerUnit": want_dpi, "space": "Model" })).unwrap();
    let hi = s.doc().unwrap().rasters.get(&key).map(|r| (r.width(), r.height())).unwrap();
    // Rough lower bound: 80% of theoretical (reader clamps to limits).
    let min_w = ((w_pt / 72.0) * want_dpi * 0.8) as u32;
    assert!(hi.0 >= min_w, "width {} < {}", hi.0, min_w);
    // A lower zoom: no downsampling — keeps the higher-resolution pixels already loaded.
    s.execute("pdfunderlay.refresh", &json!({ "pxPerUnit": 96.0, "space": "Model" })).unwrap();
    let after = s.doc().unwrap().rasters.get(&key).map(|r| (r.width(), r.height())).unwrap();
    assert_eq!(after, hi);
}

#[test]
fn a_settled_view_re_renders_the_visible_region_sharper_than_the_page_cap() {
    set_pdf_hooks(PdfHooks {
        pages: |b| draftcraft_io::pdf_read::pages(b).map_err(|e| e.to_string()),
        rasterize: |b, i, d| draftcraft_io::pdf_read::rasterize(b, i, d).map_err(|e| e.to_string()),
        rasterize_region: |b, i, ppp, r| draftcraft_io::pdf_read::rasterize_region(b, i, ppp, r).map_err(|e| e.to_string()),
        import: |b, i, v, f, t| {
            let opts = draftcraft_io::pdf_read::ImportOptions { vectors: v, fills: f, text: t };
            let (shapes, notes) = draftcraft_io::pdf_read::import(b, i, opts).map_err(|e| e.to_string())?;
            Ok((shapes, notes.images, notes.truncated))
        },
    });
    let mut s = Session::new();
    let data = base64_encode(&sample_pdf_bytes());
    let r = s.execute("pdfattach", &json!({ "path": "in-memory.pdf", "data": data })).unwrap();
    let key = format!("{}#page={}", r["path"].as_str().unwrap(), r["page"].as_i64().unwrap());
    let (img_size, insert, u_len) = {
        let d = s.doc().unwrap();
        let img =
            d.model.iter().find_map(|e| if let draftcraft_engine::doc::EntityKind::Image(i) = &e.kind { Some(i.clone()) } else { None }).unwrap();
        (img.size, img.insert.xy(), img.u.xy().len())
    };
    // A zoom that would need more than the 576 dpi full-page cap.
    let ppp = 20.0; // device pixels per PDF point
    let ppu = ppp / u_len;
    let view_w = 40.0; // points
    let view_h = 30.0;
    let x0 = img_size.x * 0.4;
    let y0 = img_size.y * 0.4;
    // World rectangle of that page patch (insert is lower-left; u is axis-aligned, units per point).
    let min = insert + draftcraft_geom::Vec2::new(x0, y0) * u_len;
    let max = insert + draftcraft_geom::Vec2::new(x0 + view_w, y0 + view_h) * u_len;
    s.execute("pdfunderlay.refresh", &json!({ "pxPerUnit": ppu, "space": "Model", "view": [min.x, min.y, max.x, max.y] })).unwrap();
    let d = s.doc().unwrap();
    let page = d.rasters.get(&key).unwrap();
    // The whole page stays within the cap (576 dpi / 6000 px).
    assert!(page.width() <= 6000, "page width {}", page.width());
    let tile = d.rasters.get(&format!("{key}#view")).expect("a view tile should be stored");
    let (sx, sy, sw, sh) = tile.source().expect("view tile should name the page rectangle it covers");
    assert!(sx <= x0 + 1.0 && sy <= y0 + 1.0, "tile origin {sx},{sy} vs view {x0},{y0}");
    assert!(sx + sw >= x0 + view_w - 1.0 && sy + sh >= y0 + view_h - 1.0, "tile {sw}x{sh} at {sx},{sy}");
    let tile_ppp = f64::from(tile.width()) / sw;
    assert!(tile_ppp >= ppp * 0.8, "tile ppp {tile_ppp} want {ppp}");
    // Sharper than the 8 px/point full-page cap.
    assert!(tile_ppp > 8.0 * 1.2, "tile ppp {tile_ppp} should beat the 8 px/point page cap");
}
