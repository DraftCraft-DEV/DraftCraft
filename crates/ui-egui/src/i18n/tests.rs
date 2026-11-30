use std::collections::BTreeSet;

use super::*;
use crate::{CadApp, Services};
use draftcraft_engine::Session;
use serde_json::json;

fn placeholders(text: &str) -> BTreeSet<&str> {
    text.split('{').skip(1).filter_map(|s| s.split_once('}').map(|(key, _)| key)).collect()
}

/// Languages with a catalog (every one but English).
fn translated() -> impl Iterator<Item = &'static Language> {
    LANGUAGES.iter().filter(|l| !l.source.is_empty())
}

#[test]
fn catalog_is_valid_and_preserves_placeholders_and_ellipses() {
    for language in &LANGUAGES {
        let (catalog, errors) = parse(language.source);
        assert!(errors.is_empty(), "{}: {errors:?}", language.code);
        for ((context, key), value) in catalog {
            assert!(["", "menu", "@plural"].contains(&context), "unknown context: {context}");
            let forms: Vec<_> = if context == "@plural" { value.split('|').collect() } else { vec![value] };
            if context == "@plural" {
                assert_eq!(forms.len(), language.plural_forms, "{}: {key}", language.code);
            }
            for form in forms {
                assert_eq!(placeholders(key), placeholders(form), "{key}");
                for suffix in ["...", "…"] {
                    assert_eq!(key.ends_with(suffix), form.ends_with(suffix), "{key}");
                }
            }
        }
        assert_eq!(tr(language.code, "a future untranslated label"), "a future untranslated label");
    }
    let (parsed, errors) = parse("broken\n\tOpen\tВідкрити\n\tOpen\tВідкрити\n\tEmpty\t\n");
    assert_eq!(parsed.len(), 1);
    assert_eq!(errors.len(), 3);
    assert_eq!(tr("unknown", "Open"), "Open");
}

/// A prompt with options is translated without its own "or": the command line adds the
/// translated " or [" before the options ("Select polyline or [Multiple]").
#[test]
fn prompts_with_options_leave_or_to_the_command_line() {
    assert_eq!(format!("{}{}", tr("de", "Select polyline"), tr("de", " or [")), "Wählen Sie eine Polylinie oder [");
    assert_eq!(format!("{}{}", tr("ko", "Specify helix height"), tr("ko", " or [")), "나선 높이 지정 또는 [");
    assert_eq!(format!("{}{}", tr("zh", "Enter delta length"), tr("zh", " or [")), "输入增量长度 或 [");
    assert_eq!(format!("{}{}", tr("vi", "Select polyline"), tr("vi", " or [")), "Chọn polyline hoặc [");
    assert_eq!(format!("{}{}", tr("vi", "Specify base radius"), tr("vi", " or [")), "Chỉ định bán kính đáy hoặc [");
}

/// What each language shows in English for now. Missing translations never fail a build:
/// `cargo xtask i18n`, a step of `cargo xtask ci`, runs this to print the list.
#[test]
#[ignore = "a report, printed by `cargo xtask i18n`"]
fn translation_gaps() {
    for language in translated() {
        let mut missing: BTreeSet<String> = missing_commands_menus_tools_and_snap_labels(language.code).into_iter().collect();
        missing.extend(missing_marked_ui_literals(language.code));
        if missing.is_empty() {
            println!("{}: nothing missing", language.code);
            continue;
        }
        println!("{}: {} strings fall back to English", language.code, missing.len());
        for source in &missing {
            println!("  {source}");
        }
    }
}

fn missing_commands_menus_tools_and_snap_labels(language: &str) -> Vec<String> {
    let mut sources = BTreeSet::new();
    sources.extend(crate::menus::MENUS.iter().copied());
    // File ▸ Open Recent is built at run time, not from a command's menu path.
    sources.extend([crate::menus::OPEN_RECENT, crate::menus::CLEAR_RECENT]);
    for c in draftcraft_engine::command_specs() {
        sources.insert(c.label);
        sources.extend(c.menu.iter().copied());
    }
    for (_, label, path, _) in crate::menus::UI_COMMANDS {
        sources.insert(*label);
        sources.extend(path.iter().copied());
    }
    for groups in [crate::palettes::DRAFTING, crate::palettes::MODELING] {
        for (name, large, small) in groups {
            sources.insert(*name);
            sources.extend(large.iter().chain(*small).map(|(_, _, label)| *label));
        }
    }
    sources.extend(draftcraft_engine::snap::mode::ALL.iter().map(|(_, name)| *name));
    // The ribbon: tab names, panel titles and every button and drop-down label.
    for tab in crate::ribbon::TABS.iter().chain(crate::ribbon::context::CONTEXT_TABS) {
        sources.insert(tab.name);
        for panel in tab.panels {
            sources.insert(panel.title);
            sources.extend(crate::ribbon::all_tools(panel).iter().map(|(_, _, label)| *label));
        }
    }
    sources.into_iter().filter(|s| !s.is_empty() && lookup(language, "", s).is_none()).map(str::to_string).collect()
}

fn missing_marked_ui_literals(language: &str) -> BTreeSet<String> {
    let modules = [
        "xrefs",
        "canvas",
        "chrome",
        "cmdline",
        "dialogs",
        "hatchdlg",
        "aliasdlg",
        "mtext_editor",
        "layers",
        "bedit",
        "palettes",
        "parametric",
        "quick",
        "vpscale",
        "options/dialog",
        "finddlg",
    ];
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    for module in modules {
        files.push(src.join(format!("{module}.rs")));
        module_files(&src.join(module), &mut files);
    }
    let mut missing = BTreeSet::new();
    for file in files {
        let source = std::fs::read_to_string(&file).unwrap();
        for marker in ["crate::tl!(", "crate::tf!("] {
            for rest in source.split(marker).skip(1) {
                // These macros require a quoted literal. Use JSON's string decoding for escapes.
                let rest = rest.trim_start();
                let mut escape = false;
                let end = rest
                    .char_indices()
                    .skip(1)
                    .find_map(|(i, c)| {
                        if escape {
                            escape = false;
                            None
                        } else if c == '\\' {
                            escape = true;
                            None
                        } else if c == '"' {
                            Some(i + 1)
                        } else {
                            None
                        }
                    })
                    .unwrap();
                let key: String = serde_json::from_str(&rest[..end]).unwrap();
                // Coordinate axes, glyph buttons and product names are not translated.
                if !["X", "Y", "B", "DraftCraft"].contains(&key.as_str()) && lookup(language, "", key.as_str()).is_none() {
                    missing.insert(key);
                }
            }
        }
    }
    missing
}

/// Every `.rs` file under `dir`, at any depth, so code split into submodules stays scanned.
fn module_files(dir: &std::path::Path, files: &mut Vec<std::path::PathBuf>) {
    if !std::fs::symlink_metadata(dir).is_ok_and(|metadata| metadata.file_type().is_dir()) {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    // `file_type` doesn't follow links, so a symlink (a directory alias or a file) is skipped,
    // not walked again as a new subtree.
    // An unreadable entry must fail the scan, not silently shrink the translation report.
    let mut paths: Vec<_> = entries
        .map(|e| {
            let e = e.expect("read module directory entry");
            let kind = e.file_type().expect("read module entry type");
            (e.path(), kind)
        })
        .collect();
    paths.sort_by(|a, b| a.0.cmp(&b.0));
    for (path, kind) in paths {
        if kind.is_dir() {
            module_files(&path, files);
        } else if kind.is_file() && path.extension().is_some_and(|x| x == "rs") {
            files.push(path);
        }
    }
}

fn assert_primary_locale_aliases() {
    for tag in ["uk", "uk-UA", "uk_UA.UTF-8", "UK-ua", " uk-UA ", "uk_UA@euro"] {
        assert_eq!(locale_language(tag), Some("uk"), "{tag}");
    }
    for tag in ["de", "de-DE", "de_DE.UTF-8", "DE-at", "de-CH"] {
        assert_eq!(locale_language(tag), Some("de"), "{tag}");
    }
    for (tag, code) in [("ru", "ru"), ("ru-RU", "ru"), ("ru_RU.UTF-8", "ru"), ("fr", "fr"), ("fr-FR", "fr"), ("fr_CA.UTF-8", "fr")] {
        assert_eq!(locale_language(tag), Some(code), "{tag}");
    }

    for tag in ["ua", "ukulele", "xx-XX", "", "garbage", "💙"] {
        assert_eq!(locale_language(tag), None, "{tag}");
    }
    assert_eq!(locale_language("pl-PL"), Some("pl"));
    assert_eq!(Preference::Auto.resolve(&["pl-PL".into(), "pt-BR".into()]), "pl");
    assert_eq!(Preference::Auto.resolve(&["fr-FR".into(), "pt-BR".into()]), "fr");
}

fn assert_portuguese_and_spanish_aliases() {
    for tag in ["pt", "pt-BR", "pt_BR.UTF-8", "PT-br"] {
        assert_eq!(locale_language(tag), Some("pt-BR"), "{tag}");
    }
    // Portugal and the other regions that write European Portuguese.
    for tag in ["pt-PT", "pt_PT.UTF-8", "PT-pt", "pt-AO", "pt_MZ.UTF-8", "pt-CV", "pt-TL", "pt-MO", "pt-CH"] {
        assert_eq!(locale_language(tag), Some("pt-PT"), "{tag}");
    }

    // Spain (and Equatorial Guinea, Andorra) and a bare `es` read Spain's catalog; every other region Latin America's.
    for tag in ["es", "es-ES", "es_ES.UTF-8", "ES-es", "es-GQ", "es-AD", "es_ES@euro"] {
        assert_eq!(locale_language(tag), Some("es"), "{tag}");
    }
    for tag in ["ES-ar", "es-419", "es-CO", "es-US", "es_CL.UTF-8", "es-PE"] {
        assert_eq!(locale_language(tag), Some("es-419"), "{tag}");
    }
    // Mexico reads its overlay on Latin American Spanish.
    for tag in ["es-MX", "es_MX.UTF-8", "ES-mx"] {
        assert_eq!(locale_language(tag), Some("es-MX"), "{tag}");
    }
}

fn assert_additional_locale_aliases() {
    for (code, tags) in [
        ("cs", &["cs", "cs-CZ", "cs_CZ.UTF-8", "CS-cz", " cs-CZ ", "cs_CZ@euro"][..]),
        ("it", &["it", "it-IT", "it_IT.UTF-8", "IT-ch", " it-CH ", "it_IT@euro"]),
        ("ko", &["ko", "ko-KR", "ko_KR.UTF-8", "KO-kr", " ko-KR ", "ko_KR@euro"]),
        ("sv", &["sv", "sv-SE", "sv_SE.UTF-8", "SV-se", " sv-SE ", "sv-FI"]),
        ("hu", &["hu", "hu-HU", "hu_HU.UTF-8", "HU-hu", " hu-HU "]),
        ("tr", &["tr", "tr-TR", "tr_TR.UTF-8", "TR-tr", " tr-TR ", "tr-CY"]),
        ("bs", &["bs", "bs-BA", "bs_BA.UTF-8", "BS-ba", " bs-BA ", "bs-Latn-BA"]),
        ("vi", &["vi", "vi-VN", "vi_VN.UTF-8", "VI-vn", " vi-VN "]),
        ("el", &["el", "el-GR", "el_GR.UTF-8", "EL-cy"]),
        ("ka", &["ka", "ka-GE", "ka_GE.UTF-8", "KA-ge", " ka-GE "]),
        ("ta", &["ta", "ta-IN", "ta_IN.UTF-8", "TA-in", " ta-LK ", "ta-SG", "ta_MY.UTF-8"]),
        ("af", &["af", "af-ZA", "af_ZA.UTF-8"]),
        ("az", &["az", "az-AZ", "az-Latn-AZ", "az_AZ.UTF-8"]),
        ("be", &["be", "be-BY", "be_BY.UTF-8"]),
        ("bg", &["bg", "bg-BG", "bg_BG.UTF-8"]),
        ("ca", &["ca", "ca-ES", "ca_ES.UTF-8", "ca-AD", "ca_ES@valencia"]),
        ("da", &["da", "da-DK", "da_DK.UTF-8"]),
        ("et", &["et", "et-EE", "et_EE.UTF-8"]),
        ("fi", &["fi", "fi-FI", "fi_FI.UTF-8"]),
        ("fil", &["fil", "fil-PH", "fil_PH.UTF-8", "tl", "tl-PH"]),
        ("gl", &["gl", "gl-ES", "gl_ES.UTF-8"]),
        ("hr", &["hr", "hr-HR", "hr_HR.UTF-8", "hr-BA"]),
        ("id", &["id", "id-ID", "id_ID.UTF-8", "in"]),
        ("ja", &["ja", "ja-JP", "ja_JP.UTF-8", "JA-jp"]),
        ("kk", &["kk", "kk-KZ", "kk_KZ.UTF-8"]),
        ("ky", &["ky", "ky-KG", "ky_KG.UTF-8"]),
        ("mn", &["mn", "mn-MN", "mn_MN.UTF-8"]),
        ("ms", &["ms", "ms-MY", "ms_MY.UTF-8", "ms-SG"]),
        ("nb", &["nb", "nb-NO", "nb_NO.UTF-8", "no", "no-NO", "nn", "nn-NO"]),
        ("nl", &["nl", "nl-NL", "nl_NL.UTF-8", "nl-BE"]),
        ("sk", &["sk", "sk-SK", "sk_SK.UTF-8"]),
        ("so", &["so", "so-SO", "so_SO.UTF-8"]),
        ("sq", &["sq", "sq-AL", "sq_AL.UTF-8", "sq-XK"]),
        ("sr", &["sr", "sr-RS", "sr_RS.UTF-8", "sr-Cyrl", "sr-Cyrl-RS", "sr-ME"]),
        ("sr-Latn", &["sr-Latn", "sr-Latn-RS", "sr_RS@latin", "SR-latn-me", "sr_RS.UTF-8@latin"]),
        ("sw", &["sw", "sw-KE", "sw_TZ.UTF-8"]),
        ("tg", &["tg", "tg-TJ", "tg_TJ.UTF-8"]),
        ("uz", &["uz", "uz-UZ", "uz-Latn-UZ", "uz_UZ.UTF-8"]),
        ("zu", &["zu", "zu-ZA", "zu_ZA.UTF-8"]),
        ("bn", &["bn", "bn-BD", "bn_IN.UTF-8", "BN-in"]),
        ("fa", &["fa", "fa-IR", "fa_IR.UTF-8", "fa-AF"]),
        ("gn", &["gn", "gn-PY", "gn_PY.UTF-8"]),
        ("he", &["he", "he-IL", "he_IL.UTF-8", "iw", "iw-IL"]),
        ("hi", &["hi", "hi-IN", "hi_IN.UTF-8"]),
        ("is", &["is", "is-IS", "is_IS.UTF-8"]),
        ("lo", &["lo", "lo-LA", "lo_LA.UTF-8"]),
        ("lt", &["lt", "lt-LT", "lt_LT.UTF-8"]),
        ("lv", &["lv", "lv-LV", "lv_LV.UTF-8"]),
        ("mk", &["mk", "mk-MK", "mk_MK.UTF-8"]),
        ("mr", &["mr", "mr-IN", "mr_IN.UTF-8"]),
        ("ne", &["ne", "ne-NP", "ne_NP.UTF-8", "ne-IN"]),
        ("ro", &["ro", "ro-RO", "ro_RO.UTF-8", "ro-MD"]),
        ("sl", &["sl", "sl-SI", "sl_SI.UTF-8"]),
        ("te", &["te", "te-IN", "te_IN.UTF-8"]),
        ("th", &["th", "th-TH", "th_TH.UTF-8"]),
        ("ur", &["ur", "ur-PK", "ur_PK.UTF-8", "ur-IN"]),
        ("am", &["am", "am-ET", "am_ET.UTF-8"]),
        ("hy", &["hy", "hy-AM", "hy_AM.UTF-8"]),
        ("my", &["my", "my-MM", "my_MM.UTF-8"]),
        ("dv", &["dv", "dv-MV", "dv_MV.UTF-8"]),
        ("km", &["km", "km-KH", "km_KH.UTF-8"]),
        ("ps", &["ps", "ps-AF", "ps_AF.UTF-8", "ps-PK"]),
        ("si", &["si", "si-LK", "si_LK.UTF-8"]),
        ("zh", &["zh", "zh-CN", "zh_CN.UTF-8", "zh-SG", "zh-Hans", "zh-Hans-CN", "zh-Hans-HK", "zh_CN@pinyin"]),
        ("zh-TW", &["zh-TW", "zh_TW.UTF-8", "ZH-tw", " zh-TW ", "zh-HK", "zh_HK.UTF-8", "zh-MO", "zh-Hant", "zh-Hant-TW", "zh-Hant-HK"]),
    ] {
        for tag in tags {
            assert_eq!(locale_language(tag), Some(code), "{tag}");
        }
    }
}

fn assert_unrecognized_locale_tags() {
    // Look-alike codes, three-letter codes and endonyms pick nothing: `se` is Northern Sami.
    let look_alikes = ["ua", "ukulele", "eu-ES", "", "garbage", "💙", "ptolemy", "cz", "csharp", "csomething", "italic"];
    let others = ["kr", "korean", "kotlin", "se", "swe", "svenska", "hun", "magyar", "tur", "türkçe", "elvish", "kat", "geo", "kab", "kartuli"];
    let tamil = ["tam", "tamil", "தமிழ்"];
    for tag in look_alikes.into_iter().chain(others).chain(tamil) {
        assert_eq!(locale_language(tag), None, "{tag}");
    }
}

fn assert_auto_locale_precedence() {
    assert_eq!(Preference::Auto.resolve(&["eu-ES".into(), "pt-BR".into()]), "pt-BR");
    assert_eq!(Preference::Auto.resolve(&["pl-PL".into(), "pt-BR".into()]), "pl");
    assert_eq!(Preference::Auto.resolve(&["fr-FR".into(), "pt-BR".into()]), "fr");
    assert_eq!(Preference::Auto.resolve(&["es-ES".into(), "pt-BR".into()]), "es");
    let locales = vec!["eu-ES".into(), "uk-UA".into(), "en-US".into()];
    assert_eq!(Preference::Auto.resolve(&locales), "uk");
    assert_eq!(Preference::English.resolve(&locales), "en");
    assert_eq!(Preference::Auto.resolve(&["en-US".into(), "uk-UA".into()]), "en");
    assert_eq!(Preference::Auto.resolve(&[]), "en");
}

fn assert_saved_preference_restoration(preference: Preference) {
    assert_eq!(Preference::restore(Some(preference.code())), preference);
    let saved = serde_json::to_string(&preference).unwrap();
    assert_eq!(saved, format!("\"{}\"", preference.code()));
    assert_eq!(serde_json::from_str::<Preference>(&saved).unwrap(), preference);
    assert_eq!(serde_json::from_value::<Preference>(json!(preference.code())).unwrap(), preference);
}

fn assert_preference_resolution(preference: Preference) {
    if preference == Preference::Auto {
        return;
    }
    assert_eq!(Preference::parse(preference.code()), Some(preference));
    // A chosen language wins over the system's; Auto takes the first system language there is.
    assert_eq!(preference.resolve(&["uk-UA".into()]), preference.code());
    if preference != Preference::English {
        assert_eq!(Preference::Auto.resolve(&["eu-ES".into(), preference.code().into(), "en-US".into()]), preference.code());
    }
}

fn assert_saved_preference_persistence(preference: Preference) {
    let mut app = CadApp::new(Session::new(), Services::default());
    app.ui.interface_language = preference;
    let mut restored = CadApp::new(Session::new(), Services::default());
    restored.load_prefs(&app.prefs_json());
    assert_eq!(restored.ui.interface_language, preference);
    restored.load_prefs(r#"{"interfaceLanguage":"klingon"}"#);
    assert_eq!(restored.ui.interface_language, preference);
}

#[test]
fn locale_and_saved_preference_resolution() {
    assert_primary_locale_aliases();
    assert_eq!(locale_language("pl-PL"), Some("pl"));
    assert_eq!(Preference::parse("pl"), Some(Preference::Polish));
    assert_portuguese_and_spanish_aliases();
    assert_additional_locale_aliases();
    assert_unrecognized_locale_tags();
    assert_auto_locale_precedence();
    assert_eq!(Preference::restore(None), Preference::Auto);
    assert_eq!(Preference::restore(Some("obsolete")), Preference::Auto);
    for preference in Preference::ALL {
        assert_saved_preference_restoration(preference);
        assert_preference_resolution(preference);
        assert_saved_preference_persistence(preference);
    }
    assert!(serde_json::from_str::<Preference>("\"unsupported\"").is_err());
    assert_eq!(serde_json::from_value::<crate::UiState>(json!({})).unwrap().interface_language, Preference::Auto);
}

#[test]
fn plural_rules_pick_the_cldr_form() {
    let uk = [0, 1, 2, 4, 5, 11, 12, 14, 21, 22, 25, 101, 111, 114, u64::MAX].map(plural_uk);
    assert_eq!(uk, [2, 0, 1, 1, 2, 2, 2, 2, 0, 1, 2, 0, 2, 2, 2]);
    assert_eq!([0, 1, 2, 5, 21, u64::MAX].map(plural_pt), [0, 0, 1, 1, 1, 1]);
    let counts = [0, 1, 2, 3, 4, 5, 10, 11, 12, 19, 20, 21, 22, 101, 102, 103, 111, 112, 120];
    assert_eq!(counts.map(plural_lt), [2, 0, 1, 1, 1, 1, 2, 2, 2, 2, 2, 0, 1, 0, 1, 1, 2, 2, 2]);
    assert_eq!(counts.map(plural_lv), [0, 1, 2, 2, 2, 2, 0, 0, 0, 0, 0, 1, 2, 1, 2, 2, 0, 0, 0]);
    assert_eq!(counts.map(plural_sl), [3, 0, 1, 2, 2, 3, 3, 3, 3, 3, 3, 3, 3, 0, 1, 2, 3, 3, 3]);
    assert_eq!(counts.map(plural_ro), [1, 0, 1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 1, 1, 1, 1, 1, 2]);
    assert_eq!(counts.map(plural_he), [2, 0, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2]);
    assert_eq!(counts.map(plural_is), [1, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 1, 0, 1, 1, 1, 1, 1]);
    assert_eq!([u64::MAX].map(plural_lt), [2]);
    // u64::MAX ends in 15: few.
    assert_eq!([u64::MAX].map(plural_ro), [1]);
    let fil = [0, 1, 2, 3, 4, 5, 6, 9, 10, 14, 16, 19, 24, 101, u64::MAX].map(crate::i18n::plural_fil);
    assert_eq!(fil, [0, 0, 0, 0, 1, 0, 1, 1, 0, 1, 1, 1, 1, 0, 0]);
    assert_eq!([0, 1, 2, 4, 5, 11, 21, 22, 25, u64::MAX].map(plural_cs), [2, 0, 1, 1, 2, 2, 2, 2, 2, 2]);
    for language in &LANGUAGES {
        for n in [0, 1, 2, 3, 5, 11, 21, 22, 101, 111, u64::MAX] {
            assert!((language.plural)(n) < language.plural_forms, "{}: {n}", language.code);
        }
    }
}

#[test]
fn counts_and_templates_follow_each_catalog_and_keep_inserted_text() {
    for language in &LANGUAGES {
        with_language(language.code, || {
            for (one, other) in [("{n} contributor", "{n} contributors"), ("{n} commit", "{n} commits")] {
                for n in [0, 1, 2, 3, 5, 11, 21, 22, 101, u64::MAX] {
                    // An overlay (es-MX) takes its base's forms for rows it doesn't hold.
                    let form = lookup(language.code, "@plural", one).and_then(|forms| forms.split('|').nth((language.plural)(n)));
                    let expected = form.unwrap_or(if n == 1 { one } else { other }).replace("{n}", &n.to_string());
                    assert_eq!(count(n, one, other), expected, "{}: {n}", language.code);
                }
            }
            // Inserted values are never looked up or substituted again.
            assert_eq!(format("Current: {color}", &[("color", "{n} Open".into())]), t("Current: {color}").replace("{color}", "{n} Open"));
            assert_eq!(format("{b}/{a}", &[("a", "А".into()), ("b", "Б".into())]), "Б/А");
        });
    }
    with_language("uk", || {
        let layers = t("Layers");
        with_language("en", || assert_eq!(t("Layers"), "Layers"));
        assert_eq!(t("Layers"), layers);
    });
    assert_eq!(t("Layers"), "Layers", "language must not leak out of a render scope");
    assert_eq!(count(2, "{n} contributor", "{n} contributors"), "2 contributors");
}

#[test]
fn the_wcs_pill_draws_its_arrow_instead_of_a_glyph_a_font_may_lack() {
    // #1541: "WCS ⌄" showed a box where the UI font had no "⌄"; the chevron is now drawn as
    // lines, so no catalog and no language paints the glyph.
    let ctx = egui::Context::default();
    let mut app = CadApp::new(Session::new(), Services::default());
    for language in &LANGUAGES {
        assert!(!language.source.contains('\u{2304}'), "{}.tsv still has the \u{2304} glyph", language.code);
        app.run("ui.language", json!({ "lang": language.code })).unwrap();
        app.logic(&ctx);
        let label = tr(app.language(), "WCS");
        let text = render(&mut app, &ctx);
        assert!(text.lines().any(|l| l == label), "{}: the pill reads {label}", language.code);
        assert!(!text.contains('\u{2304}'), "{}: no \u{2304} glyph is painted", language.code);
    }
}

fn painted_text(shapes: &[egui::epaint::ClippedShape]) -> String {
    fn collect(shape: &egui::Shape, text: &mut String) {
        match shape {
            egui::Shape::Text(s) => {
                text.push_str(s.galley.text());
                text.push('\n');
            }
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    collect(shape, text);
                }
            }
            _ => {}
        }
    }
    let mut text = String::new();
    for shape in shapes {
        collect(&shape.shape, &mut text);
    }
    text
}

fn render(app: &mut CadApp, ctx: &egui::Context) -> String {
    let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 1000.0))), ..Default::default() };
    // Windows fade in; a second pass makes their text visible without a time dependency.
    let mut text = String::new();
    for _ in 0..2 {
        let mut output = ctx.run_ui(input.clone(), |ui| app.ui(ui));
        text = painted_text(&output.shapes);
        output.textures_delta.clear();
    }
    text
}

/// The command line in the window draws a prompt's keywords itself; it puts the same words before
/// them as the engine's prompt text: " [" after a prompt for an option ("Enter an option [?/Make/…")
/// and after a question ("Fix any errors detected? [Yes/No]"), " or [" where the keywords are
/// offered besides what is asked ("Specify next point or [Undo]"), " or [" translated.
#[test]
fn the_command_line_says_or_before_keywords_as_the_prompt_does() {
    let ctx = egui::Context::default();
    for lang in ["en", "de"] {
        let mut app = CadApp::new(Session::new(), Services::default());
        app.run("ui.language", json!({ "lang": lang })).unwrap();
        app.logic(&ctx);
        app.session.cmdline("-layer").unwrap();
        let text = render(&mut app, &ctx);
        let option = format!("\n{}\n [\n", tr(lang, "Enter an option"));
        assert!(text.contains(&option), "{lang}: {option:?} in {text:?}");
        app.session.cancel();
        app.session.cmdline("line").unwrap();
        app.session.cmdline("0,0").unwrap();
        let text = render(&mut app, &ctx);
        let besides = format!("\n{}\n{}\n", tr(lang, "Specify next point"), tr(lang, " or ["));
        assert!(text.contains(&besides), "{lang}: {besides:?} in {text:?}");
        app.session.cancel();
        app.session.cmdline("audit").unwrap();
        let text = render(&mut app, &ctx);
        let question = format!("\n{}\n [\n", tr(lang, "Fix any errors detected?"));
        assert!(text.contains(&question), "{lang}: {question:?} in {text:?}");
    }
}

#[test]
fn live_switch_translates_the_shell_without_mutating_drawing_or_automation() {
    let mut app = CadApp::new(Session::new(), Services::default());
    app.ui.in_window_menu = true;
    app.session.state_mut().unwrap().title = "Open".into();
    let ctx = egui::Context::default();
    app.logic(&ctx);
    assert!(render(&mut app, &ctx).contains("Properties"));
    let commands = crate::control::all_commands(&app);
    let (menu_request, _) = crate::ControlRequest::new("ui.menu.list", json!({}));
    let crate::control::Outcome::Done(menu_before) = crate::control::handle(&mut app, &ctx, &menu_request) else { panic!("expected menu reply") };
    app.start("line");
    let prompt = crate::control::cmdline_state(&app);
    for language in translated() {
        app.run("ui.language", json!({ "lang": language.code })).unwrap();
        app.logic(&ctx);
        // Without a font for its script, a language stays chosen and the interface shows English.
        let shown = app.language();
        assert_eq!(shown, if crate::theme::can_show(language.code) { language.code } else { "en" });
        let text = render(&mut app, &ctx);
        // Fonts are a frame-only concern: the render above installs them.
        assert_eq!(app.fonts_language, Some(shown));
        for source in ["Properties", "File"] {
            assert!(text.contains(tr(shown, source)), "{}: {source}: {text}", language.code);
        }
        assert!(text.contains("Open"), "the drawing title must remain unchanged");
        assert_eq!(crate::control::cmdline_state(&app), prompt);
        assert_eq!(crate::control::all_commands(&app), commands);
        let crate::control::Outcome::Done(menu_after) = crate::control::handle(&mut app, &ctx, &menu_request) else { panic!("expected menu reply") };
        assert_eq!(menu_before, menu_after);
        assert_eq!(app.session.state().unwrap().title, "Open");
        assert_eq!(t("Properties"), "Properties", "language must not leak out of the render scope");
        assert!(app.run("ui.language", json!({"lang":"bad"})).is_err());
        app.run("ui.resetpalettes", json!({})).unwrap();
        assert_eq!(app.language(), shown);
    }
    // The general ui.set route saves the same preference and installs the same fonts.
    for code in ["ko", "zh", "en"] {
        let (request, _) = crate::ControlRequest::new("ui.set", json!({ "interfaceLanguage": code }));
        let _ = crate::control::handle(&mut app, &ctx, &request);
        assert_eq!(app.ui.interface_language, Preference::parse(code).unwrap());
        app.logic(&ctx);
        render(&mut app, &ctx);
        assert_eq!(app.fonts_language, Some(app.language()));
    }
    assert!(render(&mut app, &ctx).contains("Properties"));
    // The menu tree used by the control channel keeps its original labels and IDs.
    assert_eq!(crate::menus::tree(&app).first().unwrap().0, "File");
}

#[test]
fn dialogs_render_in_every_language_and_keep_their_source_ids() {
    for language in translated() {
        for (dialog, heading) in [
            ("dsettings", "Drafting Settings"),
            ("about", "About DraftCraft"),
            ("commands", "Command Reference"),
            ("blocks", "Blocks"),
            ("layers", "Layer Properties Manager"),
            ("qselect", "Quick Select"),
            ("parameters", "Parameters Manager"),
            ("language", "Interface Language"),
            ("hatch", "Hatch and Gradient"),
            ("options:preferences", "User Preferences"),
        ] {
            let mut app = CadApp::new(Session::new(), Services::default());
            app.ui.interface_language = Preference::parse(language.code).unwrap();
            app.ui.dialog = Some(dialog.into());
            let ctx = egui::Context::default();
            app.logic(&ctx);
            let text = render(&mut app, &ctx);
            assert!(text.contains(tr(app.language(), heading)), "{}: {dialog}: {text}", language.code);
            assert_eq!(app.ui.dialog.as_deref(), Some(dialog));
        }
    }
}

/// The letters of every catalog have glyphs in both UI families. Latin, Cyrillic and Greek come
/// from egui's bundled fonts alone, as in the web build; the scripts they lack (and Vietnamese's
/// tone-marked letters) need a font that `install_fonts` finds, and are checked only where one is
/// there.
#[test]
fn interface_fonts_cover_every_letter_in_each_catalog() {
    for language in translated() {
        let extra_font = [
            "ko", "zh", "zh-TW", "ar", "vi", "ka", "ta", "ja", "az", "gn", "he", "hi", "mr", "ne", "bn", "te", "th", "lo", "fa", "ur", "am", "hy",
            "my", "dv", "km", "si", "ps",
        ]
        .contains(&language.code);
        if extra_font && !crate::theme::can_show(language.code) {
            continue;
        }
        let ctx = egui::Context::default();
        if extra_font {
            crate::theme::install_fonts(&ctx, language.code);
        }
        let mut output = ctx.run_ui(Default::default(), |_| {});
        output.textures_delta.clear();
        let letters: BTreeSet<char> = language
            .source
            .lines()
            .filter(|line| !line.starts_with('#'))
            .filter_map(|line| line.split('\t').nth(2))
            .flat_map(str::chars)
            .filter(|c| !c.is_ascii() && c.is_alphabetic())
            .collect();
        let missing = ctx.fonts_mut(|view| {
            let mut missing = Vec::new();
            for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                // In egui 0.36, has_glyph can report a false negative for glyphs in the same
                // face as the replacement character. Check the family's actual character maps.
                let chars = view.characters(&family);
                for c in &letters {
                    if !chars.contains_key(c) {
                        missing.push(format!("{family:?}: {c} (U+{:04X})", u32::from(*c)));
                    }
                }
            }
            missing
        });
        assert!(missing.is_empty(), "{}: missing glyphs: {}", language.code, missing.join(", "));
    }
}

/// Chinese shows only with a font for it: an installed CJK font, or one this build embedded from
/// craft-fonts (the web build has no system fonts). Without either the interface stays English
/// instead of drawing boxes, and choosing it says why.
#[test]
fn chinese_needs_a_cjk_font() {
    assert_eq!(locale_language("zh-CN"), Some("zh"));
    let mut app = CadApp::new(Session::new(), Services::default());
    let r = app.run("ui.language", json!({"lang": "zh"})).unwrap();
    assert_eq!(r["interfaceLanguage"], "zh");
    let shown = crate::theme::can_show("zh");
    assert_eq!(app.language(), if shown { "zh" } else { "en" });
    assert_eq!(r["shown"], app.language());
    assert!(crate::theme::can_show("uk") && crate::theme::can_show("en"));
    if !shown {
        assert!(app.status.as_ref().is_some_and(|(s, _)| s.contains("No Chinese font")));
    }
}

#[test]
fn korean_without_a_hangul_font_stays_english_and_says_why() {
    let mut app = CadApp::new(Session::new(), Services::default());
    let r = app.run("ui.language", json!({"lang": "ko"})).unwrap();
    let shown = crate::theme::can_show("ko");
    assert_eq!(r["shown"], if shown { "ko" } else { "en" });
    assert_eq!(app.ui.interface_language, Preference::Korean);
    if !shown {
        assert!(app.status.as_ref().is_some_and(|(s, _)| s.contains("No font covers the Korean interface")));
        assert_eq!(Preference::Korean.name(), "Korean");
    }
}

#[test]
fn korean_ui_fonts_cover_the_language_picker_in_both_families() {
    if !crate::theme::can_show("ko") {
        return;
    }
    // The picker shows 한국어 in an English interface only when the CJK fonts loaded in every
    // language cover Hangul; the Korean interface itself always does, with a fallback font.
    let ctx = egui::Context::default();
    let english = crate::theme::cjk_covers_hangul();
    assert_eq!(with_language("en", || Preference::Korean.name()), if english { "한국어" } else { "Korean" });
    assert_eq!(with_language("ko", || Preference::Korean.name()), "한국어");
    crate::theme::install_fonts(&ctx, if english { "en" } else { "ko" });
    let mut output = ctx.run_ui(Default::default(), |_| {});
    output.textures_delta.clear();
    let missing = ctx.fonts_mut(|view| {
        let mut missing = Vec::new();
        for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            let chars = view.characters(&family);
            for c in "한국어".chars() {
                if !chars.contains_key(&c) {
                    missing.push(format!("{family:?}: {c}"));
                }
            }
        }
        missing
    });
    assert!(missing.is_empty(), "missing Korean picker glyphs: {}", missing.join(", "));
}

/// A Georgian noun stays singular after a numeral, so one count form; the Dimension menu and the
/// dimension object take different words. Mtavruli (U+1C90–U+1CBF) is a display style, not upper
/// case: never in the catalog.
#[test]
fn georgian_counts_menu_headings_and_no_mtavruli() {
    with_language("ka", || {
        for n in [0, 1, 2, 5, 21, u64::MAX] {
            assert_eq!(count(n, "{n} commit", "{n} commits"), format!("{n} კომიტი"));
        }
        assert_eq!(menu("Dimension"), "ზომების დატანა");
        assert_eq!(t("Dimension"), "ზომა");
    });
    let mtavruli: Vec<char> = include_str!("ka.tsv").chars().filter(|c| ('\u{1c90}'..='\u{1cbf}').contains(c)).collect();
    assert!(mtavruli.is_empty(), "{mtavruli:?}");
}

/// The production font chain covers alphanumeric ASCII in proportional and monospace, plus ⌘ ⇧ ↩ … − in proportional and ⇧ in monospace.
#[test]
fn production_font_chain_covers_latin_and_shortcut_symbols() {
    // Exercise the same chain the app installs: the workspace egui dependency enables
    // `default_fonts` and `monochrome_emoji_fonts` in production, so web and native builds
    // always start with bounded Latin and monochrome icon faces instead of an empty family.
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx, "en");
    let mut output = ctx.run_ui(Default::default(), |_| {});
    output.textures_delta.clear();
    ctx.fonts_mut(|view| {
        for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            for c in "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789".chars() {
                assert!(view.has_glyph(&egui::FontId::new(12.0, family.clone()), c), "Latin {c:?} missing in {family:?}");
            }
        }
        // Proportional shortcut labels (`Button::shortcut_text` and the translated menus) use
        // these symbols: ⌘ from the monochrome icon face, ⇧ from Hack as a bounded fallback.
        for c in ['\u{2318}', '\u{21e7}', '\u{21a9}', '\u{2026}', '\u{2212}'] {
            assert!(view.has_glyph(&egui::FontId::proportional(12.0), c), "U+{:04X} missing in Proportional", c as u32);
        }
        assert!(view.has_glyph(&egui::FontId::monospace(12.0), '\u{21e7}'), "U+21E7 shift symbol missing in Monospace");
    });
}

/// #1129: in Chinese every menu, submenu, command, tool palette and object-snap label is
/// translated, so no menu shows English entries.
#[test]
fn chinese_menus_and_commands_are_fully_translated() {
    assert_eq!(missing_commands_menus_tools_and_snap_labels("zh"), Vec::<String>::new());
}

/// #33: Traditional Chinese (Taiwan) is its own interface language, with every menu and command
/// translated, in Traditional characters, chosen by Taiwan, Hong Kong and Macau locales.
#[test]
fn traditional_chinese_is_complete_and_written_in_traditional_characters() {
    assert_eq!(missing_commands_menus_tools_and_snap_labels("zh-TW"), Vec::<String>::new());
    assert!(missing_marked_ui_literals("zh-TW").len() <= missing_marked_ui_literals("zh").len());
    assert_eq!(tr("zh-TW", "Layer"), "圖層");
    assert_eq!(tr("zh-TW", "Object Snap"), "物件鎖點");
    assert_eq!(tr("zh-TW", "Centimeters"), "公分");
    // Not one Simplified-only character among the most common ones.
    let catalog: String = LANGUAGES.iter().find(|l| l.code == "zh-TW").map(|l| l.source).unwrap_or_default().into();
    let simplified = "与个为么义于们会传体关内写决几击则创删别务动区单历参双发变号后图圆块处备复头对导将层带应开强当录态总扩换数断无时显机来极构标样检点电画确离积称类线组经结绘统续编缩网联节范获装见观规视览计认记设识试该语误请读调资转软载输边达过运还这进连选释长闭问间页项须预题颜";
    let found: Vec<char> = catalog
        .lines()
        .filter(|l| !l.starts_with('#'))
        .flat_map(|l| l.split('\t').nth(2).unwrap_or_default().chars())
        .filter(|c| simplified.contains(*c))
        .collect();
    assert!(found.is_empty(), "Simplified characters in zh_tw.tsv: {found:?}");
    let mut app = CadApp::new(Session::new(), Services::default());
    let r = app.run("ui.language", json!({"lang": "zh-TW"})).unwrap();
    assert_eq!(r["interfaceLanguage"], "zh-TW");
    assert_eq!(app.language(), if crate::theme::can_show("zh-TW") { "zh-TW" } else { "en" });
    assert_eq!(Preference::TraditionalChinese.native_name(), "繁體中文");
}

/// Bosnian counts: 1, 21 `one`; 2–4, 22–24 (not 12–14) `few`; everything else `other`.
#[test]
fn bosnian_counts_take_one_few_other() {
    let forms: Vec<usize> = [0, 1, 2, 4, 5, 11, 12, 14, 21, 22, 25, 111].into_iter().map(plural_uk).collect();
    assert_eq!(forms, [2, 0, 1, 1, 2, 2, 2, 2, 0, 1, 2, 2]);
    assert_eq!(Preference::parse("bs"), Some(Preference::Bosnian));
    assert_eq!(Preference::Bosnian.native_name(), "Bosanski");
}

/// Tamil counts take the English forms (one, other). Tamil shows only with a font that has its
/// letters, an installed Tamil font or the craft-fonts Tamil face, and only the Tamil interface
/// loads one, so the picker writes தமிழ் there and Tamil in every other. Without a font the
/// interface stays English and choosing Tamil says why.
#[test]
fn tamil_takes_two_forms_and_needs_a_tamil_font() {
    assert_eq!(Preference::parse("ta"), Some(Preference::Tamil));
    assert_eq!(Preference::Tamil.native_name(), "தமிழ்");
    let ta = LANGUAGES.iter().find(|l| l.code == "ta").unwrap();
    assert_eq!(ta.plural_forms, 2);
    with_language("ta", || {
        assert_eq!(count(1, "{n} commit", "{n} commits"), "1 கமிட்");
        assert_eq!(count(5, "{n} commit", "{n} commits"), "5 கமிட்கள்");
        assert_eq!(t("Layers"), "அடுக்குகள்");
    });
    assert_eq!(with_language("en", || Preference::Tamil.name()), "Tamil");
    let mut app = CadApp::new(Session::new(), Services::default());
    let r = app.run("ui.language", json!({"lang": "ta"})).unwrap();
    let shown = crate::theme::can_show("ta");
    assert_eq!(r["interfaceLanguage"], "ta");
    assert_eq!(r["shown"], if shown { "ta" } else { "en" });
    assert_eq!(app.ui.interface_language, Preference::Tamil);
    if shown {
        assert_eq!(with_language("ta", || Preference::Tamil.name()), "தமிழ்");
    } else {
        assert!(app.status.as_ref().is_some_and(|(s, _)| s.contains("No Tamil font")));
        assert_eq!(with_language("ta", || Preference::Tamil.name()), "Tamil");
    }
}

/// Vietnamese has one form for every count, and shows only with an interface font that has its
/// tone-marked letters; without one it stays English and says why.
#[test]
fn vietnamese_takes_one_form_and_needs_a_font_with_its_letters() {
    assert_eq!(Preference::parse("vi"), Some(Preference::Vietnamese));
    assert_eq!(Preference::Vietnamese.native_name(), "Tiếng Việt");
    let vi = LANGUAGES.iter().find(|l| l.code == "vi").unwrap();
    assert_eq!(vi.plural_forms, 1);
    assert!([0, 1, 2, 5, 21, 111].into_iter().all(|n| (vi.plural)(n) == 0));
    let mut app = CadApp::new(Session::new(), Services::default());
    let r = app.run("ui.language", json!({"lang": "vi"})).unwrap();
    let shown = crate::theme::can_show("vi");
    assert_eq!(r["shown"], if shown { "vi" } else { "en" });
    if !shown {
        assert!(app.status.as_ref().is_some_and(|(s, _)| s.contains("Vietnamese letters")));
        assert_eq!(Preference::Vietnamese.name(), "Vietnamese");
    }
}

#[test]
fn polish_plural_forms() {
    for (n, expected) in [(0, 2), (1, 0), (2, 1), (4, 1), (5, 2), (12, 2), (14, 2), (21, 2), (22, 1), (24, 1), (25, 2), (101, 2), (102, 1), (112, 2)]
    {
        assert_eq!(plural_pl(n), expected, "n={n}");
    }
}

/// Every language in a script egui's bundled faces lack shows only with a font for it, an installed
/// one ([`crate::theme::script_font`], [`crate::theme::latin_font`]) or the craft-fonts face that
/// carries the script. Without one the interface stays English, the status line says why and the
/// picker reads the English name; with one the interface switches and reads the native name.
#[test]
fn languages_in_other_scripts_need_a_font_and_say_why() {
    let cases = [
        (Preference::Hebrew, "he", "עברית", "Hebrew", "No Hebrew font"),
        (Preference::Hindi, "hi", "हिन्दी", "Hindi", "No Devanagari font"),
        (Preference::Marathi, "mr", "मराठी", "Marathi", "No Devanagari font"),
        (Preference::Nepali, "ne", "नेपाली", "Nepali", "No Devanagari font"),
        (Preference::Bengali, "bn", "বাংলা", "Bengali", "No Bengali font"),
        (Preference::Telugu, "te", "తెలుగు", "Telugu", "No Telugu font"),
        (Preference::Thai, "th", "ไทย", "Thai", "No Thai font"),
        (Preference::Lao, "lo", "ລາວ", "Lao", "No Lao font"),
        (Preference::Persian, "fa", "فارسی", "Persian", "Arabic-script font"),
        (Preference::Urdu, "ur", "اردو", "Urdu", "Arabic-script font"),
        (Preference::Guarani, "gn", "Avañe'ẽ", "Guarani", "ẽ and ỹ"),
        (Preference::Amharic, "am", "አማርኛ", "Amharic", "No Ethiopic font"),
        (Preference::Armenian, "hy", "Հայերեն", "Armenian", "No Armenian font"),
        (Preference::Burmese, "my", "မြန်မာ", "Burmese", "No Myanmar font"),
        (Preference::Dhivehi, "dv", "ދިވެހި", "Dhivehi", "No Thaana font"),
        (Preference::Khmer, "km", "ខ្មែរ", "Khmer", "No Khmer font"),
        (Preference::Sinhala, "si", "සිංහල", "Sinhala", "No Sinhala font"),
        (Preference::Pashto, "ps", "پښتو", "Pashto", "Arabic-script font"),
    ];
    for (preference, code, native, english, why) in cases {
        assert_eq!(Preference::parse(code), Some(preference));
        assert_eq!(preference.native_name(), native);
        // A Latin-script name shows wherever the loaded system font has its letters (as Tiếng Việt
        // does); a name in another script only in an interface in that script.
        let in_english = if code == "gn" && crate::theme::shows_latin("gn", "en") { native } else { english };
        assert_eq!(with_language("en", || preference.name()), in_english, "{code}");
        let mut app = CadApp::new(Session::new(), Services::default());
        let r = app.run("ui.language", json!({"lang": code})).unwrap();
        let shown = crate::theme::can_show(code);
        assert_eq!(r["interfaceLanguage"], code);
        assert_eq!(r["shown"], if shown { code } else { "en" }, "{code}");
        if shown {
            assert_eq!(with_language(code, || preference.name()), native, "{code}");
        } else {
            assert!(app.status.as_ref().is_some_and(|(s, _)| s.contains(why)), "{code}: {:?}", app.status);
            assert_eq!(with_language(code, || preference.name()), english, "{code}");
        }
    }
}

/// Latin and Cyrillic languages added with wave 2 need no extra font, and their counts take the
/// forms of their own plural rule.
#[test]
fn wave_two_counts_take_their_own_forms() {
    for (code, forms) in [
        ("lt", 3),
        ("lv", 3),
        ("sl", 4),
        ("ro", 3),
        ("he", 3),
        ("is", 2),
        ("mk", 2),
        ("fa", 2),
        ("ur", 2),
        ("gn", 1),
        ("am", 2),
        ("hy", 2),
        ("my", 1),
        ("dv", 2),
        ("km", 1),
        ("si", 2),
        ("ps", 2),
        ("pt-PT", 2),
    ] {
        let language = LANGUAGES.iter().find(|l| l.code == code).unwrap();
        assert_eq!(language.plural_forms, forms, "{code}");
    }
    for code in ["lt", "lv", "sl", "ro", "is", "mk", "pt-PT", "es-419"] {
        assert!(crate::theme::can_show(code), "{code}");
    }
}

/// Mexican Spanish is an overlay: its own rows where Mexico's usage differs, Latin American
/// Spanish for everything else, English only where neither has the string.
#[test]
fn mexican_spanish_overlays_latin_american_spanish() {
    assert_eq!(overlay_base("es-MX"), Some("es-419"));
    assert_eq!(Preference::parse("es-MX"), Some(Preference::MexicanSpanish));
    let own = catalog("es-MX").map_or(0, |c| c.len());
    let base = catalog("es-419").map_or(0, |c| c.len());
    assert!(own < base, "an overlay holds only the rows that differ");
    // A row the overlay lacks comes from es-419.
    let inherited = catalog("es-419")
        .and_then(|b| b.iter().find(|((ctx, key), _)| ctx.is_empty() && catalog("es-MX").is_none_or(|o| !o.contains_key(&("", *key)))))
        .map(|((_, key), value)| (*key, *value));
    if let Some((key, value)) = inherited {
        assert_eq!(tr("es-MX", key), value);
    }
    // A row the overlay holds wins over es-419.
    if let Some(((_, key), value)) = catalog("es-MX").and_then(|o| o.iter().find(|((ctx, _), _)| ctx.is_empty())) {
        assert_eq!(tr("es-MX", key), *value);
    }
    assert_eq!(tr("es-MX", "a future untranslated label"), "a future untranslated label");
    with_language("es-MX", || assert_eq!(count(2, "{n} commit", "{n} commits"), with_language("es-419", || count(2, "{n} commit", "{n} commits"))));
}

/// The alphabet each interface language is written in (ISO 15924), for the fallback rule.
fn script(code: &str) -> &'static str {
    match code {
        "ru" | "uk" | "be" | "bg" | "mk" | "sr" | "kk" | "ky" | "mn" | "tg" => "Cyrl",
        "ar" | "fa" | "ur" | "ps" => "Arab",
        "he" => "Hebr",
        "dv" => "Thaa",
        "hi" | "mr" | "ne" => "Deva",
        "bn" => "Beng",
        "ta" => "Taml",
        "te" => "Telu",
        "si" => "Sinh",
        "th" => "Thai",
        "lo" => "Laoo",
        "my" => "Mymr",
        "km" => "Khmr",
        "am" => "Ethi",
        "hy" => "Armn",
        "ka" => "Geor",
        "el" => "Grek",
        "zh" => "Hans",
        "zh-TW" => "Hant",
        "ja" => "Jpan",
        "ko" => "Kore",
        _ => "Latn",
    }
}

/// Fallbacks follow the alphabet: a language falls back only to languages written the same way,
/// except Serbian (its readers read both alphabets) and Traditional Chinese (which reads Simplified).
/// Every target exists, none is the language itself, and every chain is listed explicitly.
#[test]
fn fallbacks_stay_in_the_same_alphabet() {
    // Serbian readers read both alphabets, so Cyrillic Serbian may fall back to Latin Serbian and
    // its Latin-script neighbours.
    let exempt = [("sr", "sr-Latn"), ("sr", "hr"), ("sr", "bs"), ("sr-Latn", "sr"), ("zh-TW", "zh")];
    for language in &LANGUAGES {
        for f in fallbacks(language.code) {
            assert!(LANGUAGES.iter().any(|l| l.code == *f), "{}: unknown fallback {f}", language.code);
            assert_ne!(*f, language.code);
            assert!(
                script(language.code) == script(f) || exempt.contains(&(language.code, *f)),
                "{} ({}) falls back to {f} ({})",
                language.code,
                script(language.code),
                script(f)
            );
        }
    }
    // Alphabet conflicts fall back to English, not to the nearest relative in another script.
    for code in ["pl", "cs", "sk", "sl", "ka", "hy", "lv", "lt", "fa", "ur", "dv"] {
        assert!(fallbacks(code).iter().all(|f| script(f) == script(code)), "{code}");
    }
    for code in ["pl", "sl", "ka", "hy", "lv", "lt", "fa", "ur", "dv", "en", "de", "ja", "ko"] {
        assert!(fallbacks(code).is_empty(), "{code} falls back to English");
    }
}

/// A missing string comes from the closest language before English: Spain's Spanish and Brazilian
/// Portuguese from Latin American Spanish, Belarusian from Russian, Traditional from Simplified
/// Chinese. Counts take the forms of the language the row came from.
#[test]
fn a_missing_string_comes_from_the_fallback_language() {
    // A row only Latin American Spanish has stands in for Spain's Spanish and Brazilian Portuguese.
    let es419 = catalog("es-419").unwrap();
    let only_419 = es419
        .iter()
        .find(|((ctx, key), _)| {
            ctx.is_empty()
                && catalog("es").is_none_or(|c| !c.contains_key(&("", *key)))
                && catalog("pt-BR").is_none_or(|c| !c.contains_key(&("", *key)))
        })
        .map(|((_, key), value)| (*key, *value));
    if let Some((key, value)) = only_419 {
        assert_eq!(tr("es", key), value);
        assert_eq!(tr("pt-BR", key), value);
    }
    assert_eq!(tr("be", "a future untranslated label"), "a future untranslated label", "English comes last");
    assert_eq!(fallbacks("zh-TW"), &["zh"]);
    assert_eq!(fallbacks("pt-PT"), &["pt-BR", "es-419"]);
}

/// A close call (Ukrainian, Romanian, Albanian, Uzbek, Somali) falls back to its related
/// language only when the user chose it; otherwise, and for automation, to English.
#[test]
fn a_close_call_uses_the_related_language_only_when_chosen() {
    for (code, related) in [("uk", "ru"), ("ro", "it"), ("sq", "it"), ("uz", "tr"), ("so", "ar")] {
        assert_eq!(close_call(code), Some(related));
        assert!(fallbacks(code).is_empty(), "{code}: no fallback unless the user chooses one");
    }
    // A string Russian has and Ukrainian lacks.
    let ru = catalog("ru").unwrap();
    let uk = catalog("uk").unwrap();
    let Some((key, value)) = ru.iter().find(|((ctx, key), _)| ctx.is_empty() && !uk.contains_key(&("", *key))).map(|((_, k), v)| (*k, *v)) else {
        return;
    };
    assert_eq!(with_language_and_fallback("uk", false, || t(key)), key, "English until chosen");
    assert_eq!(with_language_and_fallback("uk", true, || t(key)), value, "Russian once chosen");
    assert_eq!(with_language("uk", || t(key)), key, "automation's default is English");
}

/// Ukrainian's fallback is the user's choice: `ui.language` takes it (never asking), it is kept
/// across restarts, a choice outside the two is refused, and the Interface Language dialog asks
/// while it is unanswered. A language without a close call has nothing to choose.
#[test]
fn the_close_call_choice_is_set_kept_and_asked_for() {
    let mut app = CadApp::new(Session::new(), Services::default());
    let r = app.run("ui.language", json!({"lang": "uk"})).unwrap();
    assert_eq!(r["fallback"], serde_json::Value::Null, "not asked yet: English");
    assert!(!app.fallback_related());
    // The dialog asks while it is unanswered (in the interface language, so match the English key
    // only when Ukrainian lacks the row).
    app.ui.dialog = Some("language".into());
    let ctx = egui::Context::default();
    let text = render(&mut app, &ctx);
    let asked = with_language("uk", || t("Some phrases aren't translated into {language} yet. Show them in:").to_string());
    let head = asked.split('{').next().unwrap_or_default().trim().to_string();
    assert!(text.contains(&head), "the question is shown: {head}");
    let r = app.run("ui.language", json!({"lang": "uk", "fallback": "ru"})).unwrap();
    assert_eq!(r["fallback"], "ru");
    assert!(app.fallback_related());
    let mut restored = CadApp::new(Session::new(), Services::default());
    restored.load_prefs(&app.prefs_json());
    assert_eq!(restored.ui.interface_fallback.get("uk").map(String::as_str), Some("ru"));
    assert!(app.run("ui.language", json!({"lang": "uk", "fallback": "pl"})).is_err());
    assert!(app.run("ui.language", json!({"lang": "de", "fallback": "en"})).is_err(), "German has nothing to choose");
    app.run("ui.language", json!({"lang": "uk", "fallback": "en"})).unwrap();
    assert!(!app.fallback_related());
    // A saved answer that is no longer valid is ignored.
    let mut odd = CadApp::new(Session::new(), Services::default());
    odd.load_prefs(r#"{"interfaceFallback": {"uk": "pl", "de": "en", "ro": "it"}}"#);
    assert_eq!(odd.ui.interface_fallback.len(), 1);
}
