//! Proxy graphics decoding, on small streams built here. The 2D cases are ported from CADCraft
//! (storytold/cadcraft@6db635aa, MIT OR Apache-2.0); the 3D, shell and mesh cases are DraftCraft's.

use super::*;

/// A chunk of type `kind`, its data padded to four bytes.
fn chunk(kind: u32, data: &[u8]) -> Vec<u8> {
    let mut d = data.to_vec();
    d.resize(d.len().div_ceil(4) * 4, 0);
    let mut out = ((8 + d.len()) as u32).to_le_bytes().to_vec();
    out.extend(kind.to_le_bytes());
    out.extend(d);
    out
}
/// Proxy graphics: the header (total size, chunk count), then the chunks.
fn graphics(chunks: &[Vec<u8>]) -> Vec<u8> {
    let body: Vec<u8> = chunks.concat();
    let mut out = ((8 + body.len()) as u32).to_le_bytes().to_vec();
    out.extend((chunks.len() as u32).to_le_bytes());
    out.extend(body);
    out
}
fn p3(x: f64, y: f64, z: f64) -> Vec<u8> {
    [x, y, z].iter().flat_map(|v| v.to_le_bytes()).collect()
}
fn pt(x: f64, y: f64) -> Vec<u8> {
    p3(x, y, 0.0)
}
fn words(v: &[u32]) -> Vec<u8> {
    v.iter().flat_map(|w| w.to_le_bytes()).collect()
}
fn tables() -> ProxyTables {
    ProxyTables {
        layers: vec!["0".into(), "BALLOONS".into()],
        linetypes: vec!["Continuous".into(), "DASHED".into()],
        styles: vec![("Standard".into(), "txt".into()), ("ISO".into(), "isocp.shx".into())],
    }
}
fn decode(chunks: &[Vec<u8>]) -> Vec<Entity> {
    proxy_entities(&graphics(chunks), &tables(), Handle(0x35))
}

/// A balloon as a mechanical add-on stores one: layer, colour, a circle, the leader and the
/// number as TEXT2.
#[test]
fn a_balloon_becomes_circle_line_and_text() {
    let mut text2 = pt(173.0, 112.0);
    text2.extend(p3(0.0, 0.0, 1.0));
    text2.extend(pt(1.0, 0.0));
    text2.extend(b"12\0\0");
    text2.extend(2i32.to_le_bytes());
    text2.extend(0i32.to_le_bytes());
    for v in [6.0f64, 1.0, 0.0, 0.0] {
        text2.extend(v.to_le_bytes());
    }
    text2.extend([0u8; 20]);
    text2.extend(b"ISOCP.SHX\0\0\0\0\0");
    let mut circle = pt(175.0, 115.0);
    circle.extend(6.0f64.to_le_bytes());
    circle.extend(p3(0.0, 0.0, 1.0));
    let mut leader = 2u32.to_le_bytes().to_vec();
    leader.extend(pt(170.0, 111.0));
    leader.extend(pt(150.0, 90.0));
    let es = decode(&[chunk(16, &1u32.to_le_bytes()), chunk(14, &1u32.to_le_bytes()), chunk(2, &circle), chunk(6, &leader), chunk(11, &text2)]);
    assert_eq!(es.len(), 3);
    assert!(es.iter().all(|e| e.handle == Handle(0x35) && e.common.layer == "BALLOONS" && e.common.color == Color::Index(1)));
    assert!(matches!(&es[0].kind, EntityKind::Circle(c) if c.center == Vec3::new(175.0, 115.0, 0.0) && c.radius == 6.0));
    assert!(matches!(&es[1].kind, EntityKind::Line(l) if l.b == Vec3::new(150.0, 90.0, 0.0)));
    assert!(matches!(&es[2].kind, EntityKind::Text(t) if t.value == "12" && t.height == 6.0 && t.style == "ISO" && t.rotation == 0.0));
}

/// Without layer and colour chunks the picture takes the object's own (layer 0, ByBlock).
#[test]
fn unset_traits_are_the_objects() {
    let mut leader = 3u32.to_le_bytes().to_vec();
    for (x, y) in [(0.0, 0.0), (10.0, 0.0), (10.0, 5.0)] {
        leader.extend(pt(x, y));
    }
    let es = decode(&[chunk(6, &leader), chunk(16, &u32::MAX.to_le_bytes()), chunk(18, &32766u32.to_le_bytes())]);
    let e = es.first().expect("polyline");
    assert_eq!(
        (e.common.layer.as_str(), e.common.color, e.common.linetype.as_str(), e.common.lineweight),
        ("0", Color::ByBlock, "ByBlock", Lineweight::ByBlock)
    );
    assert!(matches!(&e.kind, EntityKind::LwPolyline(p) if p.vertices.len() == 3 && !p.closed));
}

/// ATTRIBUTE_FILL is a trait like the colour: 1 fills every polygon and circle until a 2 ends it.
#[test]
fn fill_is_a_trait_until_turned_off() {
    let mut tri = 3u32.to_le_bytes().to_vec();
    for (x, y) in [(0.0, 0.0), (4.0, 0.0), (2.0, 3.0)] {
        tri.extend(pt(x, y));
    }
    let mut dot = pt(5.0, 5.0);
    dot.extend(0.5f64.to_le_bytes());
    dot.extend(p3(0.0, 0.0, 1.0));
    let (on, off) = (chunk(20, &1u32.to_le_bytes()), chunk(20, &2u32.to_le_bytes()));
    let es = decode(&[on, chunk(7, &tri), chunk(2, &dot), off, chunk(7, &tri)]);
    let kinds: Vec<&str> = es.iter().map(|e| e.kind.type_name()).collect();
    assert_eq!(kinds, ["Hatch", "Polyline", "Hatch", "Circle", "Polyline"]);
}

/// A quarter arc counter-clockwise from 0°, and the same sweep around a downward normal, which
/// runs clockwise in plan (from 0° to -90°).
#[test]
fn arcs_follow_their_normal() {
    let arc = |nz: f64| {
        let mut a = pt(0.0, 0.0);
        a.extend(2.0f64.to_le_bytes());
        a.extend(p3(0.0, 0.0, nz));
        a.extend(pt(1.0, 0.0));
        a.extend(std::f64::consts::FRAC_PI_2.to_le_bytes());
        a.extend(0u32.to_le_bytes());
        match decode(&[chunk(4, &a)]).first().map(|e| e.kind.clone()) {
            Some(EntityKind::Arc(a)) => (a.start, a.end, a.radius),
            other => panic!("{other:?}"),
        }
    };
    let (s, e, r) = arc(1.0);
    assert!(s.abs() < 1e-9 && (e - std::f64::consts::FRAC_PI_2).abs() < 1e-9 && (r - 2.0).abs() < 1e-9);
    let (s, e, _) = arc(-1.0);
    let norm = |a: f64| a.rem_euclid(std::f64::consts::TAU);
    assert!((norm(s) - norm(-std::f64::consts::FRAC_PI_2)).abs() < 1e-9 && norm(e).abs() < 1e-9, "{s} {e}");
}

#[test]
fn a_pushed_matrix_moves_what_follows_until_popped() {
    let mut m = [0.0f64; 16];
    (m[0], m[5], m[10], m[15], m[3], m[7]) = (2.0, 2.0, 1.0, 1.0, 100.0, 50.0);
    let mut circle = pt(1.0, 1.0);
    circle.extend(1.0f64.to_le_bytes());
    circle.extend(p3(0.0, 0.0, 1.0));
    let push: Vec<u8> = m.iter().flat_map(|v| v.to_le_bytes()).collect();
    let es = decode(&[chunk(29, &push), chunk(2, &circle), chunk(31, &[]), chunk(2, &circle)]);
    assert!(matches!(&es[0].kind, EntityKind::Circle(c) if c.center == Vec3::new(102.0, 52.0, 0.0) && c.radius == 2.0));
    assert!(matches!(&es[1].kind, EntityKind::Circle(c) if c.center == Vec3::new(1.0, 1.0, 0.0) && c.radius == 1.0));
}

/// A circle standing in a vertical plane (a pipe's end seen from above) stays in that plane: a
/// closed 3D polyline whose points are all on the circle, which a plan view sees edge-on.
#[test]
fn a_circle_off_the_xy_plane_keeps_its_place_in_space() {
    let mut circle = p3(10.0, 0.0, 5.0);
    circle.extend(2.0f64.to_le_bytes());
    circle.extend(p3(1.0, 0.0, 0.0));
    let es = decode(&[chunk(2, &circle)]);
    let EntityKind::Polyline3d(p) = &es[0].kind else { panic!("{:?}", es[0].kind) };
    assert!(p.closed && p.points.len() > 8);
    let c = Vec3::new(10.0, 0.0, 5.0);
    assert!(p.points.iter().all(|q| ((*q - c).len() - 2.0).abs() < 1e-9 && (q.x - 10.0).abs() < 1e-9));
    assert!(p.points.iter().any(|q| q.z > 6.9) && p.points.iter().any(|q| q.z < 3.1), "it rises and falls around its centre");
}

/// A polyline whose points are at different heights is a 3D polyline; one at a single height a
/// polyline at that elevation.
#[test]
fn polylines_keep_their_heights() {
    let mut up = 3u32.to_le_bytes().to_vec();
    up.extend([p3(0.0, 0.0, 0.0), p3(1.0, 0.0, 2.0), p3(1.0, 1.0, 4.0)].concat());
    let mut level = 3u32.to_le_bytes().to_vec();
    level.extend([p3(0.0, 0.0, 7.0), p3(1.0, 0.0, 7.0), p3(1.0, 1.0, 7.0)].concat());
    let es = decode(&[chunk(6, &up), chunk(6, &level)]);
    assert!(matches!(&es[0].kind, EntityKind::Polyline3d(p) if p.points.len() == 3 && p.points[2].z == 4.0));
    assert!(matches!(&es[1].kind, EntityKind::LwPolyline(p) if p.elevation == 7.0));
}

/// A shell: a square and a triangle, the triangle's last side hidden by the edge visibility the
/// data ends with.
#[test]
fn a_shell_becomes_a_polyface_mesh_with_its_hidden_edges() {
    let mut s = 4u32.to_le_bytes().to_vec();
    s.extend([p3(0.0, 0.0, 0.0), p3(1.0, 0.0, 0.0), p3(1.0, 1.0, 0.0), p3(0.0, 0.0, 1.0)].concat());
    let list = [4u32, 0, 1, 2, 3, 3, 0, 1, 3];
    s.extend(words(&[list.len() as u32]));
    s.extend(words(&list));
    // Edges: flags 16 (visibility), 7 edges; faces: none; vertices: none.
    s.extend(words(&[16, 1, 1, 1, 1, 1, 1, 0, 0, 0]));
    let es = decode(&[chunk(9, &s)]);
    let EntityKind::PolyfaceMesh(m) = &es[0].kind else { panic!("{:?}", es[0].kind) };
    assert_eq!(m.vertices.len(), 4);
    assert_eq!(m.faces, vec![[1, 2, 3, 4], [1, 2, -4, 0]]);
    // Without trailing data that reads to the end, every edge shows.
    let mut bare = s.clone();
    bare.truncate(bare.len() - 4 * 10);
    bare.extend(words(&[16, 1]));
    let es = decode(&[chunk(9, &bare)]);
    assert!(matches!(&es[0].kind, EntityKind::PolyfaceMesh(m) if m.faces.iter().flatten().all(|i| *i >= 0)));
}

/// A face of more than four points is a fan of triangles whose inner sides don't show; a hole
/// isn't a face.
#[test]
fn a_shell_face_of_many_points_is_a_fan() {
    let mut s = 6u32.to_le_bytes().to_vec();
    for i in 0..6 {
        let a = std::f64::consts::TAU * f64::from(i) / 6.0;
        s.extend(p3(a.cos(), a.sin(), 3.0));
    }
    let list = [5u32, 0, 1, 2, 3, 4, (-3i32) as u32, 5, 1, 2];
    s.extend(words(&[list.len() as u32]));
    s.extend(words(&list));
    let es = decode(&[chunk(9, &s)]);
    let EntityKind::PolyfaceMesh(m) = &es[0].kind else { panic!("{:?}", es[0].kind) };
    assert_eq!(m.faces.len(), 3, "a pentagon is three triangles, the hole none");
    let hidden = m.faces.iter().flatten().filter(|i| **i < 0).count();
    assert_eq!(hidden, 4, "the two inner sides, each hidden from both triangles");
}

/// A mesh of rows and columns is a polyface mesh of quadrilaterals.
#[test]
fn a_mesh_becomes_quadrilaterals() {
    let mut m = words(&[2, 3]);
    for r in 0..2 {
        for c in 0..3 {
            m.extend(p3(f64::from(c), f64::from(r), f64::from(r + c)));
        }
    }
    let es = decode(&[chunk(8, &m)]);
    let EntityKind::PolyfaceMesh(pm) = &es[0].kind else { panic!("{:?}", es[0].kind) };
    assert_eq!((pm.vertices.len(), pm.faces.len()), (6, 2));
    assert_eq!(pm.faces[0], [1, 2, 5, 4]);
}

/// Text in a vertical plane isn't drawn (it would read as a smear in plan); text lying flat is.
#[test]
fn only_text_parallel_to_xy_is_drawn() {
    let text = |normal: Vec<u8>| {
        let mut t = pt(0.0, 0.0);
        t.extend(normal);
        t.extend(pt(1.0, 0.0));
        for v in [2.5f64, 1.0, 0.0] {
            t.extend(v.to_le_bytes());
        }
        t.extend(b"NOTE\0");
        chunk(10, &t)
    };
    assert_eq!(decode(&[text(p3(0.0, 0.0, 1.0))]).len(), 1);
    assert!(decode(&[text(p3(0.0, 1.0, 0.0))]).is_empty());
}

#[test]
fn the_bytes_come_from_the_310_groups_after_the_size() {
    let tag = |code: i32, value: &str| RawTag { code, value: value.into() };
    let u = Unknown {
        dxf_type: "ACAD_PROXY_ENTITY".into(),
        tags: vec![tag(90, "498"), tag(92, "5"), tag(310, "0102"), tag(310, "030405FF"), tag(93, "0")],
        graphics: Vec::new(),
    };
    assert_eq!(u.proxy_graphics_bytes(), [1, 2, 3, 4, 5]);
    let bad = Unknown { tags: vec![tag(92, "4"), tag(310, "01zz")], ..u.clone() };
    assert!(bad.proxy_graphics_bytes().is_empty());
    // The size group is the first after the AcDbProxyEntity marker.
    let marked = Unknown {
        tags: vec![
            tag(100, "AcDbEntity"),
            tag(160, "2"),
            tag(310, "EEEE"),
            tag(100, "AcDbProxyEntity"),
            tag(90, "498"),
            tag(92, "3"),
            tag(310, "010203"),
        ],
        ..u.clone()
    };
    assert_eq!(marked.proxy_graphics_bytes(), [1, 2, 3]);
    // A size far past the data gives the data there is.
    let short = Unknown { tags: vec![tag(92, "16000000"), tag(310, "0102")], ..u };
    assert_eq!(short.proxy_graphics_bytes(), [1, 2]);
    // The groups a reader writes read back as the same bytes.
    let bytes: Vec<u8> = (0..300u32).map(|i| (i % 251) as u8).collect();
    let mut tags = vec![tag(100, "AcDbProxyEntity"), tag(90, "498")];
    tags.extend(proxy_graphics_tags(&bytes));
    let back = Unknown { dxf_type: "ACAD_PROXY_ENTITY".into(), tags, graphics: Vec::new() };
    assert_eq!(back.proxy_graphics_bytes(), bytes);
}

/// Truncated chunks, sizes past the end, huge counts and garbage draw what they can and never
/// panic.
#[test]
fn hostile_graphics_do_not_panic() {
    let mut huge = u32::MAX.to_le_bytes().to_vec();
    huge.extend(pt(1.0, 1.0));
    let mut nan = pt(f64::NAN, 0.0);
    nan.extend(1.0f64.to_le_bytes());
    let cases: Vec<Vec<u8>> = vec![
        Vec::new(),
        vec![0; 7],
        graphics(&[chunk(6, &huge)]),
        graphics(&[chunk(2, &nan)]),
        graphics(&[chunk(8, &words(&[u32::MAX, u32::MAX]))]),
        graphics(&[chunk(8, &words(&[65_536, 65_536]))]),
        graphics(&[chunk(9, &words(&[1, 0, 0, 0, 0, 0, 0, u32::MAX]))]),
        graphics(&[chunk(9, &[p3(0.0, 0.0, 0.0), words(&[3, 3, 3, 0, 9, 1])].concat())]),
        graphics(&[chunk(11, &[0xFF; 30])]),
        graphics(&[chunk(38, &[0x41; 77])]),
        graphics(&[chunk(29, &[1; 40])]),
        graphics(&[chunk(31, &[]), chunk(31, &[])]),
        [graphics(&[chunk(2, &pt(0.0, 0.0))]), vec![0xFF; 9]].concat(),
        {
            let mut g = graphics(&[]);
            g.extend(1_000u32.to_le_bytes());
            g.extend(2u32.to_le_bytes());
            g
        },
    ];
    for g in cases {
        let _ = proxy_entities(&g, &tables(), Handle(1));
    }
}

/// A kept object's class is found by its class number (a proxy) or its type, and its proxy
/// capability flags come from the CLASS record; a number outside the class order finds nothing.
#[test]
fn the_flags_come_from_the_objects_class() {
    let tag = |code: i32, value: &str| RawTag { code, value: value.into() };
    let mut d = crate::Drawing::new_metric();
    let f = std::sync::Arc::make_mut(&mut d.foreign);
    f.classes.push(vec![tag(1, "PIPEPART"), tag(90, "1")]);
    f.classes.push(vec![tag(1, "VALVE"), tag(90, "4095")]);
    f.class_order = vec!["OTHER".into(), "PIPEPART".into()];
    let proxy = |number: &str| Unknown {
        dxf_type: "ACAD_PROXY_ENTITY".into(),
        tags: vec![tag(100, "AcDbEntity"), tag(91, "9"), tag(100, "AcDbProxyEntity"), tag(90, "498"), tag(91, number)],
        graphics: Vec::new(),
    };
    assert_eq!(d.proxy_flags(&proxy("501")), Some(1));
    assert_eq!(d.proxy_flags(&proxy("500")), None, "a class the drawing doesn't keep");
    for bad in ["499", "502", "-1", "x", "99999999999999999999"] {
        assert_eq!(d.proxy_flags(&proxy(bad)), None, "{bad}");
    }
    let valve = Unknown { dxf_type: "valve".into(), tags: Vec::new(), graphics: Vec::new() };
    assert_eq!(d.proxy_flags(&valve), Some(4095));
}

/// The end of an object's fields in an AutoCAD 2007 or later file: a last bit of 0 (no text), or
/// 1 after the size of the text before it (16 bits, or 31 with the high bit set), which must fit.
#[test]
fn fields_end_with_the_flag_of_their_text() {
    assert!(!proxy_string_tail_fits(&[], 0));
    assert!(proxy_string_tail_fits(&[0x00], 1));
    assert!(proxy_string_tail_fits(&[0xA5, 0xC3, 0xE0], 20));
    assert!(!proxy_string_tail_fits(&[0xA5, 0xC3, 0xF0], 20));
    // 8 bits of text, its size (8, little-endian), the flag.
    assert!(proxy_string_tail_fits(&[0xAB, 0x08, 0x00, 0x80], 25));
    assert!(!proxy_string_tail_fits(&[0xAB, 0x09, 0x00, 0x80], 25));
    // The long form: the high word, then the low word with its top bit set.
    assert!(proxy_string_tail_fits(&[0xAB, 0x00, 0x00, 0x08, 0x80, 0x80], 41));
    assert!(!proxy_string_tail_fits(&[0xAB, 0x00, 0x01, 0x08, 0x80, 0x80], 41));
    // A flag with no room for a size, and a bit count past the bytes.
    assert!(!proxy_string_tail_fits(&[0xFF], 8));
    assert!(proxy_string_tail_fits(&[0x00], usize::MAX));
}
