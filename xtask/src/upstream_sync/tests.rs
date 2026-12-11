use super::*;

fn rules() -> Rules {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf();
    Rules::load(&root).unwrap()
}

fn scratch(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("draftcraft-upstream-sync-test-{name}-{}", std::process::id()))
}

#[test]
fn the_rules_in_the_repository_parse_and_the_ledger_too() {
    let r = rules();
    assert!(is_sha(&r.fork_base));
    assert_eq!(r.areas["model"], ["crates/doc", "crates/geom"]);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    ledger(root).unwrap();
}

#[test]
fn upstream_names_become_ours() {
    let r = rules();
    let cases = [
        ("use cadcraft_doc::Drawing;", "use draftcraft_doc::Drawing;"),
        ("cadcraft-cli --version", "draftcraft-cli --version"),
        ("CADCRAFT_CONFIG_DIR", "DRAFTCRAFT_CONFIG_DIR"),
        ("CADCraft opens it", "DraftCraft opens it"),
        ("CadCraft and Cadcraft", "DraftCraft and Draftcraft"),
        ("ai.storyteller.cadcraft.drawing", "dev.draftcraft.draftcraft.drawing"),
        ("https://github.com/storytold/cadcraft/releases", "https://github.com/DraftCraft-DEV/DraftCraft/releases"),
        ("ghcr.io/storytold/cadcraft:latest", "ghcr.io/draftcraft-dev/draftcraft:latest"),
        ("apps/cadcraft/src/main.rs", "apps/draftcraft/src/main.rs"),
    ];
    for (theirs, ours) in cases {
        assert_eq!(r.rename(theirs).unwrap(), ours, "{theirs}");
        assert!(r.leftovers(ours).is_empty(), "{ours}");
    }
}

#[test]
fn protected_strings_are_kept_as_they_are() {
    let r = rules();
    for kept in [
        "Copyright (c) the ArtCraft Team and the CADCraft contributors",
        "ported from storytold/cadcraft@46acac72",
        "see storytold/cadcraft#1708",
        "https://github.com/storytold/cadcraft/commit/46acac72",
        "https://github.com/storytold/cadcraft/issues/12",
        "https://github.com/storytold/cadcraft/pull/3454",
        "the storytold/cadcraft-corpus drawings",
        "craft-fonts craft-libs craft-dwg",
    ] {
        assert_eq!(r.rename(kept).unwrap(), kept);
        assert!(r.leftovers(kept).is_empty(), "{kept}");
    }
    // A protected string beside a name that is not protected: only the name changes.
    assert_eq!(r.rename("cadcraft_geom (CADCraft contributors)").unwrap(), "draftcraft_geom (CADCraft contributors)");
    // The characters used to set protected strings aside are refused, not mangled.
    assert!(r.rename("a \u{E000}0\u{E001} b").is_err());
}

#[test]
fn leftovers_find_names_the_rules_missed() {
    let r = rules();
    assert_eq!(r.leftovers("let dir = \"~/.CadCraft\";"), ["cadcraft"]);
    assert_eq!(r.leftovers("ai.storyteller.solidcraft"), ["ai.storyteller"]);
    assert!(r.leftovers("draftcraft and the CADCraft contributors").is_empty());
}

#[test]
fn globs_match_one_segment_or_many() {
    assert!(glob("crates/solid/**", "crates/solid/src/lib.rs"));
    assert!(glob("crates/io/src/acis*", "crates/io/src/acis_file.rs"));
    assert!(!glob("crates/io/src/acis*", "crates/io/src/acis/x.rs"));
    assert!(glob("crates/doc/src/entity/solid3d.rs", "crates/doc/src/entity/solid3d.rs"));
    assert!(!glob("crates/doc/src/entity/solid3d.rs", "crates/doc/src/entity/solid3d.rs.bak"));
    assert!(glob("**/tests.rs", "crates/doc/src/tests.rs"));
    let r = rules();
    for ours in [
        "crates/doc/src/entity/solid3d.rs",
        "crates/doc/src/dynblock/author.rs",
        "crates/geom/src/bezier.rs",
        "crates/dwg/src/lib.rs",
        "crates/ui-egui/src/ribbon.rs",
    ] {
        assert!(r.is_owned(ours), "{ours}");
    }
    assert!(!r.is_owned("crates/doc/src/extents.rs"));
}

#[test]
fn the_ledger_takes_good_rows_and_names_bad_ones() {
    let head = LEDGER_COLUMNS.join("\t");
    let good = format!(
        "# comment\n{head}\ndf659744..8fc84a70\t2026-12-08\tmodel\tmixed\tPULLED\t#160\tproxy graphics\n0bd4d54f\t2026-11-04\tmodel\thot\tSKIPPED\t-\tsuperseded-by-ours\n"
    );
    let rows = parse_ledger(&good).unwrap();
    assert_eq!(rows.len(), 2);
    assert!(ledger_has(&rows, "0bd4d54f0000000000000000000000000000000a"));
    assert!(!ledger_has(&rows, "8fc84a70"), "a range row does not stand for its end commit");
    for bad in [
        format!("{head}\nxyz\t2026-12-08\tmodel\thot\tPULLED\t-\tr\n"),
        format!("{head}\n0bd4d54f\t2026-13-08\tmodel\thot\tPULLED\t-\tr\n"),
        format!("{head}\n0bd4d54f\t2026-12-08\tmodel\thot\tTAKEN\t-\tr\n"),
        format!("{head}\n0bd4d54f\t2026-12-08\tmodel\thot\tPULLED\t160\tr\n"),
        format!("{head}\n0bd4d54f\t2026-12-08\tmodel\thot\tPULLED\t-\n"),
        "upstream\tdate\n".to_string(),
    ] {
        assert!(parse_ledger(&bad).is_err(), "{bad}");
    }
}

/// Our file at the fork had upstream's text; since then we added our own line and upstream added
/// theirs elsewhere: both stay.
#[test]
fn their_change_lands_beside_ours() {
    let r = rules();
    let dir = scratch("beside");
    let base = "use cadcraft_geom::Vec2;\n\nfn a() {}\n\nfn b() {}\n";
    let theirs = "use cadcraft_geom::Vec2;\n\nfn a() {}\n\nfn b() {}\n\nfn proxy() {}\n";
    let ours = "use draftcraft_geom::Vec2;\n\nfn a() {}\nfn solid3d() {}\n\nfn b() {}\n";
    let m = merge_file(&r, "crates/doc/src/entity.rs", Some(base.as_bytes()), Some(theirs.as_bytes()), Some(ours), &dir).unwrap();
    assert_eq!(m.outcome, Outcome::Clean);
    let text = m.result.unwrap();
    assert!(text.contains("fn solid3d() {}") && text.contains("fn proxy() {}") && text.contains("draftcraft_geom"), "{text}");
    assert!(m.leftovers.is_empty());
}

#[test]
fn the_same_lines_changed_on_both_sides_are_a_conflict_not_theirs() {
    let r = rules();
    let dir = scratch("conflict");
    let base = "fn size() -> f64 { 1.0 }\n";
    let theirs = "fn size() -> f64 { 2.0 }\n";
    let ours = "fn size() -> f64 { 3.0 }\n";
    let m = merge_file(&r, "crates/doc/src/x.rs", Some(base.as_bytes()), Some(theirs.as_bytes()), Some(ours), &dir).unwrap();
    assert_eq!(m.outcome, Outcome::Conflict(1));
    let text = m.result.unwrap();
    assert!(text.contains("3.0") && text.contains("2.0") && text.contains("ours (DraftCraft)"), "{text}");
}

#[test]
fn ours_is_never_overwritten_or_deleted() {
    let r = rules();
    let dir = scratch("owned");
    let m = merge_file(&r, "crates/doc/src/entity/solid3d.rs", Some(b"a\n"), Some(b"b\n"), Some("mine\n"), &dir).unwrap();
    assert_eq!((m.outcome, m.result), (Outcome::Owned, None));
    let m = merge_file(&r, "crates/doc/src/old.rs", Some(b"a\n"), None, Some("mine\n"), &dir).unwrap();
    assert_eq!((m.outcome, m.result), (Outcome::DeletedUpstream, None));
    let m = merge_file(&r, "crates/doc/src/moved.rs", Some(b"a\n"), Some(b"b\n"), None, &dir).unwrap();
    assert_eq!((m.outcome, m.result), (Outcome::MissingHere, None));
}

#[test]
fn every_other_case_is_named() {
    let r = rules();
    let dir = scratch("cases");
    let new = merge_file(&r, "crates/doc/src/entity/proxy.rs", None, Some(b"use cadcraft_color::Rgb;\n"), None, &dir).unwrap();
    assert_eq!(new.outcome, Outcome::New);
    assert_eq!(new.result.as_deref(), Some("use draftcraft_color::Rgb;\n"));
    let same = merge_file(&r, "crates/doc/src/a.rs", Some(b"cadcraft\n"), Some(b"cadcraft\n"), Some("draftcraft\n"), &dir).unwrap();
    assert_eq!(same.outcome, Outcome::Unchanged);
    let already = merge_file(&r, "crates/doc/src/a.rs", Some(b"x\n"), Some(b"x\ny\n"), Some("x\ny\n"), &dir).unwrap();
    assert_eq!(already.outcome, Outcome::AlreadyIn);
    let denied = merge_file(
        &r,
        "crates/doc/Cargo.toml",
        Some(b"[dependencies]\n"),
        Some(b"[dependencies]\ncraft-dxf = \"1\"\n"),
        Some("[dependencies]\n"),
        &dir,
    )
    .unwrap();
    assert_eq!(denied.outcome, Outcome::Denied("craft-dxf".into()));
    let binary = merge_file(&r, "crates/doc/src/a.bin", Some(&[0xff, 0xfe]), Some(&[0xff]), Some("x"), &dir).unwrap();
    assert_eq!(binary.outcome, Outcome::Binary);
    let flagged = merge_file(&r, "crates/doc/src/a.rs", Some(b"x\n"), Some(b"x\n// Additional Tools > BURST\n"), Some("x\n"), &dir).unwrap();
    assert_eq!((flagged.outcome, flagged.flags), (Outcome::Clean, vec!["Additional Tools".to_string()]));
    let both = merge_file(&r, "crates/doc/src/b.rs", None, Some(b"theirs\n"), Some("ours\n"), &dir).unwrap();
    assert!(matches!(both.outcome, Outcome::BothAdded(n) if n > 0));
}

#[test]
fn the_merge_writes_only_inside_the_repository() {
    for ok in ["crates/doc/src/lib.rs", "a", "crates/doc/src/entity/proxy.rs"] {
        assert!(is_safe_path(ok), "{ok}");
    }
    for bad in ["", "/etc/passwd", "../x", "crates/../../x", "crates/./x", "crates//x", "c:\\x", "a\\b", "a\0b", "crates/doc/"] {
        assert!(!is_safe_path(bad), "{bad:?}");
    }
}

#[test]
fn options_parse() {
    let o =
        Opts::parse(&["merge", "--from", "df659744", "--to", "8fc84a70", "--area", "model", "--path", "crates/doc/src/entity", "--write"]).unwrap();
    assert_eq!(o.positional, ["merge"]);
    assert_eq!((o.from.as_deref(), o.to.as_deref(), o.area.as_deref(), o.write), (Some("df659744"), Some("8fc84a70"), Some("model"), true));
    assert_eq!(o.paths, ["crates/doc/src/entity"]);
    assert!(Opts::parse(&["merge", "--to"]).is_err());
    assert!(Opts::parse(&["merge", "--force"]).is_err());
}

/// The gate runs before the commit that adds a file, so a new file not yet added to git is
/// checked too; an ignored one (`target/`) is not.
#[test]
fn the_check_sees_new_files_not_yet_added() {
    let dir = scratch("untracked");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("docs/upstream-sync")).unwrap();
    std::fs::create_dir_all(dir.join("crates")).unwrap();
    std::fs::create_dir_all(dir.join("target")).unwrap();
    let ours = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("docs/upstream-sync/ledger.tsv");
    let header: String = std::fs::read_to_string(ours)
        .unwrap()
        .lines()
        .take_while(|l| !is_sha(l.split('\t').next().unwrap_or("")))
        .map(|l| format!("{l}\n"))
        .collect();
    std::fs::write(dir.join("docs/upstream-sync/ledger.tsv"), header).unwrap();
    std::fs::write(dir.join(".gitignore"), "/target\n").unwrap();
    let git = |args: &[&str]| assert!(Command::new("git").arg("-C").arg(&dir).args(args).status().unwrap().success(), "{args:?}");
    git(&["init", "-q"]);
    let r = rules();
    assert!(check(&dir, &r).is_ok());
    std::fs::write(dir.join("target/old.rs"), "use cadcraft_doc::Drawing;\n").unwrap();
    assert!(check(&dir, &r).is_ok(), "ignored paths are not checked");
    std::fs::write(dir.join("crates/new.rs"), "use cadcraft_doc::Drawing;\n// CADCraft contributors\n").unwrap();
    assert_eq!(check(&dir, &r), Err("upstream-sync check: 1 problem(s)".to_string()));
    std::fs::remove_dir_all(&dir).unwrap();
}
