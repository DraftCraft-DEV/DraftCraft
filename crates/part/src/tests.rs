#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use super::*;

fn plate() -> Part {
    Part {
        mark: "P-104".into(),
        material: "Steel".into(),
        grade: "S355J2".into(),
        thickness: Some(12.7),
        grain: Some(90.0),
        may_mirror: false,
        priority: 5,
        order: "O 1".into(),
        revision: "B".into(),
        profile: "PL12.7".into(),
        code: "B".into(),
        ..Part::default()
    }
}

#[test]
fn a_part_reads_back_as_it_was_written() {
    for p in [plate(), Part { mark: "ü 名".into(), thickness: Some(0.1 + 0.2), ..Part::default() }] {
        assert_eq!(Part::decode(&p.encode()), Found::Read(p.clone()));
        // Only codes an XRECORD can hold.
        assert!(p.encode().iter().all(|g| (1..=369).contains(&g.code) && g.value.len() <= 255));
    }
}

#[test]
fn a_field_of_a_later_minor_change_is_kept_and_a_newer_version_is_told_apart() {
    let mut g = plate().encode();
    g.extend([Group::new(3, "coating"), Group::new(1, "Zinc"), Group::new(3, "layers"), Group::new(90, "2")]);
    let p = Part::decode(&g).read().unwrap();
    assert_eq!(p.extra, vec![("coating".into(), Field::Text("Zinc".into())), ("layers".into(), Field::Whole(2))]);
    assert_eq!(p.encode(), g, "written back as read");
    g[0].value = "DEV part 2".into();
    assert_eq!(Part::decode(&g), Found::Newer(2));
    assert_eq!(PartCopy::decode(&[Group::new(1, "DEV part copy 9")]), Found::Newer(9));
    assert_eq!(KeptNc1::decode(&[Group::new(1, "DEV nc1 3")]), Found::Newer(3));
}

#[test]
fn damaged_records_are_never_partly_right() {
    let ok = plate().encode();
    let damaged = |g: Vec<Group>| assert!(matches!(Part::decode(&g), Found::Damaged(_)), "{g:?}");
    damaged(vec![]);
    damaged(vec![Group::new(1, "something else 1")]);
    damaged(vec![Group::new(1, "DEV part 0")]);
    damaged(vec![Group::new(1, "DEV part 1")]); // no mark
    damaged(vec![Group::new(1, "DEV part copy 1")]);
    for cut in 1..ok.len() {
        // Cut after a whole field it is a shorter part; inside one it is damaged.
        let found = Part::decode(&ok[..cut]);
        assert_eq!(found.clone().read().is_some(), cut % 2 == 1 && cut > 1, "{cut}: {found:?}");
    }
    let with = |code: i32, name: &str, v: &str| {
        let mut g = vec![Group::new(1, "DEV part 1"), Group::new(3, "mark"), Group::new(1, "A")];
        g.extend([Group::new(3, name), Group::new(code, v)]);
        g
    };
    for (code, name, v) in [
        (40, "thickness", "NaN"),
        (40, "thickness", "inf"),
        (40, "thickness", "-1"),
        (40, "thickness", "1e300"),
        (1, "thickness", "12"),
        (290, "mayRotate", "7"),
        (90, "priority", "99999999999"),
        (1, "mark", "B"),
        (330, "owner", "1F"),
        (1, "", "x"),
    ] {
        damaged(with(code, name, v));
    }
    damaged(with(1, "grade", &"x".repeat(MAX_TEXT + 1)));
    let many: Vec<Group> = std::iter::once(Group::new(1, "DEV part 1"))
        .chain((0..=MAX_FIELDS).flat_map(|i| [Group::new(3, format!("f{i}")), Group::new(90, "1")]))
        .collect();
    damaged(many);
}

#[test]
fn a_field_takes_only_what_it_holds() {
    let mut p = plate();
    let before = p.clone();
    for (f, v) in [
        ("colour", Some(Field::Text("red".into()))),
        ("mark", None),
        ("mark", Some(Field::Text("  ".into()))),
        ("mark", Some(Field::Text("a\nb".into()))),
        ("thickness", Some(Field::Real(0.0))),
        ("thickness", Some(Field::Real(f64::NAN))),
        ("grain", Some(Field::Real(1000.0))),
        ("mayRotate", Some(Field::Whole(1))),
        ("priority", Some(Field::Real(1.5))),
    ] {
        assert!(p.set(f, v.clone()).is_err(), "{f} {v:?}");
    }
    assert_eq!(p, before);
    p.set("GRADE", Some(Field::Text(" S275 ".into()))).unwrap();
    p.set("thickness", Some(Field::Whole(10))).unwrap();
    p.set("grain", None).unwrap();
    assert_eq!((p.grade.as_str(), p.thickness, p.grain), ("S275", Some(10.0), None));
    for f in FIELDS {
        assert_eq!(field_name(&f.to_uppercase()), Some(f));
    }
}

#[test]
fn a_copys_data_reads_back() {
    let c = PartCopy { quantity: 12, sheet: Some(3), extra: vec![("x".into(), Field::Real(1.5))] };
    assert_eq!(PartCopy::decode(&c.encode()), Found::Read(c));
    for q in ["0", "-4", "2000000"] {
        let g = [Group::new(1, "DEV part copy 1"), Group::new(3, "quantity"), Group::new(90, q)];
        assert!(matches!(PartCopy::decode(&g), Found::Damaged(_)), "{q}");
    }
}

#[test]
fn a_mark_tag_leaves_other_applications_data_alone() {
    let other = vec![Group::new(1001, "ACME"), Group::new(1000, "DEV part tag 1"), Group::new(1000, "not ours")];
    assert_eq!(tagged(&other), None);
    let mut x = other.clone();
    x.extend(tag("P-104"));
    x.extend([Group::new(1001, "LAST"), Group::new(1070, "1")]);
    assert_eq!(tagged(&x).as_deref(), Some("P-104"));
    assert_eq!(untagged(&x), [other, vec![Group::new(1001, "LAST"), Group::new(1070, "1")]].concat());
    // A damaged tag is no tag.
    for bad in [vec![Group::new(1001, TAG_APP)], vec![Group::new(1001, TAG_APP), Group::new(1000, "DEV part tag 1")]] {
        assert_eq!(tagged(&bad), None);
    }
    assert_eq!(tagged(&tag("")), None);
}

#[test]
fn an_nc1_file_is_kept_byte_for_byte() {
    let long = format!("ST\n{}\nEN\n", "x".repeat(400));
    for text in ["ST\r\n  P1\r\nEN\r\n", "ST\n  P1\nEN", "\n\n", "ST\r\n mixed\nEN\n", "ST\n Größe\nEN\n", "ST\n\ttab\nEN\n", "", "\n", long.as_str()]
    {
        for (changed, solid) in [(false, None), (true, None), (false, Some(SolidCheck { faces: 12, edges: 30, volume: 1234.5678901234567 }))] {
            let k = KeptNc1 { bytes: text.as_bytes().to_vec(), changed, solid };
            let g = k.encode().unwrap();
            assert!(g.iter().all(|g| g.value.len() <= 255 && !g.value.contains(['\n', '\r', '\t'])), "{text:?}");
            assert_eq!(KeptNc1::decode(&g), Found::Read(k), "{text:?}");
        }
    }
    let bytes: Vec<u8> = (0..=255).cycle().take(3000).collect();
    let k = KeptNc1 { bytes, ..KeptNc1::default() };
    assert_eq!(KeptNc1::decode(&k.encode().unwrap()), Found::Read(k));
    let bad = |body: Vec<Group>| {
        let g = [vec![Group::new(1, "DEV nc1 1"), Group::new(290, "0")], body].concat();
        assert!(matches!(KeptNc1::decode(&g), Found::Damaged(_)), "{g:?}");
    };
    bad(vec![Group::new(90, "x"), Group::new(90, "1"), Group::new(40, "1.0")]);
    bad(vec![Group::new(310, "ABC")]);
    bad(vec![Group::new(310, "zz")]);
    bad(vec![Group::new(310, "é")]);
    bad(vec![Group::new(290, "1")]);
    bad(vec![Group::new(290, "1"), Group::new(290, "1"), Group::new(1, "ST"), Group::new(310, "00")]);
}

#[test]
fn names_are_safe_and_told_apart() {
    let none = |_: &str| false;
    assert_eq!(block_name(" P/104*a ", none), "P-104-a");
    assert_eq!(block_name("*D12", none), "-D12");
    for empty in ["", "   ", "***", "..", "\u{1}"] {
        assert_eq!((block_name(empty, none), file_name(empty, none)), ("PART".to_string(), "PART".to_string()), "{empty:?}");
    }
    assert_eq!(block_name("P1", |n| n == "P1" || n == "P1 (2)"), "P1 (3)");
    assert_eq!(file_name("../../etc/passwd", none), "-..-etc-passwd");
    assert_eq!(file_name("C:\\x", none), "C--x");
    for (mark, want) in [("con", "_con"), ("NUL.txt", "_NUL.txt"), ("Com1", "_Com1"), ("COM10", "COM10"), ("a.", "a"), (".b", "b")] {
        assert_eq!(file_name(mark, none), want);
    }
    assert!(block_name(&"x".repeat(5000), none).len() <= 100);
}
