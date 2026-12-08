//! Checks on the native package definitions that need no packaging tools, so they run on every
//! platform with the workspace tests (the Windows Installer checks themselves need Windows:
//! `packaging/windows/check-install-policy.ps1`).

#[cfg(test)]
mod tests {
    /// The Windows Installer identity CADCraft's packages use (`packaging/windows/cadcraft.wxs`
    /// upstream): its upgrade code and component GUIDs. DraftCraft 1.0.0–2.2.2 shipped with the
    /// same ones, so each installer removed the other app or refused to install (#35).
    const CADCRAFT_IDS: [&str; 3] =
        ["119D7D76-0167-4A9E-8F37-09DA0235F68E", "2AC18056-48DE-4079-AB79-4FDEF4FBB075", "76029CD7-EBDB-420F-AC34-FF0E82A99E32"];

    fn read(path: &str) -> String {
        std::fs::read_to_string(crate::root().join(path)).unwrap()
    }

    /// The value of `attr="…"` in the first element of `xml` that starts with `element`.
    fn attr<'a>(xml: &'a str, element: &str, attr: &str) -> &'a str {
        let start = xml.find(element).unwrap_or_else(|| panic!("no {element}"));
        let tag = &xml[start..start + xml[start..].find('>').unwrap()];
        let at = tag.find(&format!(" {attr}=\"")).unwrap_or_else(|| panic!("{element} has no {attr}")) + attr.len() + 3;
        &tag[at..at + tag[at..].find('"').unwrap()]
    }

    /// `packaging/dev-family.json`: the identity each app has on a computer, and which apps are DEV apps.
    fn family() -> serde_json::Value {
        serde_json::from_str(&read("packaging/dev-family.json")).unwrap()
    }

    /// The identity kinds whose values are specific enough to look for in another app's files
    /// (a bare name such as `solidcraft` also occurs in prose and comments; those kinds are only
    /// compared across apps).
    const STRICT: [&str; 7] = [
        "windowsUpgradeCodes",
        "windowsComponentGuids",
        "windowsRegistryKeys",
        "windowsProgIds",
        "macBundleIds",
        "linuxAppIds",
        "controlTokenPrefixes",
    ];

    fn values(app: &serde_json::Value, kind: &str) -> Vec<String> {
        app[kind].as_array().unwrap_or_else(|| panic!("{kind} is not a list")).iter().map(|v| v.as_str().unwrap().to_string()).collect()
    }

    /// The text of every file that carries DraftCraft's identity, with JSON's doubled backslashes
    /// undone, so a registry key reads the same in the manifest as in the `.wxs`.
    fn identity_files() -> Vec<(String, String)> {
        fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            let Ok(entries) = std::fs::read_dir(dir) else { return };
            for e in entries.flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, out);
                } else {
                    out.push(p);
                }
            }
        }
        let root = crate::root();
        let mut paths = Vec::new();
        walk(&root.join("packaging"), &mut paths);
        paths.push(root.join("crates/engine/src/settings_dir.rs"));
        paths.push(root.join("crates/mcp/src/control_token.rs"));
        paths
            .into_iter()
            .filter(|p| p.file_name().is_none_or(|n| n != "dev-family.json") && p.extension().is_none_or(|e| e != "md"))
            .filter_map(|p| {
                let text = std::fs::read_to_string(&p).ok()?;
                let name = p.strip_prefix(&root).unwrap().display().to_string();
                Some((name, text.replace("\\\\", "\\")))
            })
            .collect()
    }

    /// Every app is listed once as a DEV app or as another community's, and only DEV apps have a copy
    /// of this table.
    #[test]
    fn every_app_is_either_a_dev_app_or_another_apps() {
        let family = family();
        let apps = family["apps"].as_object().unwrap();
        let dev: Vec<&str> = family["devApps"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
        let other = family["otherApps"].as_object().unwrap();
        for name in apps.keys() {
            let is_dev = dev.contains(&name.as_str());
            let is_other = other.contains_key(name);
            assert!(is_dev != is_other, "`{name}` must be in exactly one of devApps and otherApps");
        }
        for name in dev.iter().copied().chain(other.keys().map(String::as_str)) {
            assert!(apps.contains_key(name), "`{name}` is in devApps or otherApps but has no row in apps");
        }
        for name in family["copies"].as_object().unwrap().keys() {
            assert!(dev.contains(&name.as_str()), "`{name}` has a copy of this table but is not a DEV app");
        }
        assert!(dev.contains(&family["self"].as_str().unwrap()), "this repository's app is a DEV app");
    }

    /// The first time two apps shared an installer identity, each removed the other (#35).
    /// No identity value may belong to two apps, whatever the kind: upgrade code, component GUID,
    /// registry key, ProgID, bundle id, Linux id, package, settings folder, token, URL scheme, default
    /// port or MCP server name.
    #[test]
    fn no_two_family_apps_share_an_identity() {
        let family = family();
        let apps = family["apps"].as_object().unwrap();
        assert!(apps.len() >= 4, "DraftCraft, CADCraft, SolidCraft and SteelCraft are all listed");
        let mut seen: std::collections::BTreeMap<(String, String), String> = std::collections::BTreeMap::new();
        for (name, app) in apps {
            for (kind, list) in app.as_object().unwrap() {
                let own: std::collections::BTreeSet<String> =
                    list.as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_ascii_lowercase()).collect();
                for value in own {
                    if let Some(other) = seen.insert((kind.clone(), value.clone()), name.clone()) {
                        panic!("{kind} `{value}` belongs to both {other} and {name}: two apps would replace or block each other");
                    }
                }
            }
        }
        // The retired value is the one DraftCraft shared with CADCraft; it is now only ever matched
        // by its version range, never claimed as an identity.
        let retired = &family["retired"][0];
        let code = retired["windowsUpgradeCode"].as_str().unwrap().to_ascii_uppercase();
        assert_eq!(values(&apps["cadcraft"], "windowsUpgradeCodes"), vec![code.clone()], "the shared code is CADCraft's");
        assert!(!values(&apps["draftcraft"], "windowsUpgradeCodes").contains(&code), "DraftCraft no longer claims it");
    }

    /// The table cannot drift from the packaging: every value DraftCraft declares is used by its
    /// files, the installer declares no other component GUID, and no other app's value appears.
    #[test]
    fn draftcraft_packaging_uses_its_own_identity_and_no_other_apps() {
        let family = family();
        let me = family["self"].as_str().unwrap();
        assert_eq!(me, "draftcraft");
        let files = identity_files();
        assert!(files.len() > 5, "the packaging files were found");
        let everything: String = files.iter().map(|(_, t)| t.as_str()).collect::<Vec<_>>().join("\n");
        let everything_lower = everything.to_ascii_lowercase();
        let apps = family["apps"].as_object().unwrap();

        // Everything DraftCraft declares is in use. Bare names are matched as whole words, case
        // aside, so `draftcraft` in `/usr/bin/draftcraft` counts and a prefix of another word does not.
        for (kind, list) in apps[me].as_object().unwrap() {
            for value in list.as_array().unwrap() {
                let value = value.as_str().unwrap();
                if matches!(kind.as_str(), "urlSchemes") {
                    continue;
                }
                assert!(
                    everything_lower.contains(&value.to_ascii_lowercase()),
                    "{kind} `{value}` is declared in dev-family.json but no packaging file uses it"
                );
            }
        }

        // The installer's component GUIDs are exactly the declared ones.
        let wxs = read("packaging/windows/draftcraft.wxs").to_ascii_uppercase();
        let mut in_wxs: Vec<String> = wxs.match_indices(" GUID=\"").map(|(i, _)| wxs[i + 7..i + 7 + 36].to_string()).collect();
        in_wxs.sort();
        let mut declared: Vec<String> = values(&apps[me], "windowsComponentGuids").iter().map(|g| g.to_ascii_uppercase()).collect();
        declared.sort();
        assert_eq!(in_wxs, declared, "every component GUID in draftcraft.wxs is declared in dev-family.json, and the other way round");

        // No other app's identity appears anywhere in DraftCraft's packaging, except the retired
        // code on the lines that match its version range.
        let retired = family["retired"][0]["windowsUpgradeCode"].as_str().unwrap().to_ascii_lowercase();
        for (name, other) in apps {
            if name == me {
                continue;
            }
            for kind in STRICT {
                for value in values(other, kind) {
                    let needle = value.to_ascii_lowercase();
                    for (file, text) in &files {
                        for line in text.lines().filter(|l| !l.to_ascii_lowercase().contains(&retired)) {
                            assert!(!line.to_ascii_lowercase().contains(&needle), "{file} uses {name}'s {kind} `{value}`: {line}");
                        }
                    }
                }
            }
        }
    }

    fn version(v: &str) -> (u64, u64, u64) {
        let n: Vec<u64> = v.split('.').map(|p| p.parse().unwrap()).collect();
        (n[0], n[1], n[2])
    }

    #[test]
    fn the_windows_installer_has_its_own_identity_and_leaves_cadcraft_alone() {
        let wxs = read("packaging/windows/draftcraft.wxs");
        let policy: serde_json::Value = serde_json::from_str(&read("packaging/windows/install-policy.json")).unwrap();
        // Its own upgrade code, the one the policy checker expects.
        let code = attr(&wxs, "<Package ", "UpgradeCode");
        assert_eq!(policy["upgradeCode"], code);
        // No upgrade code or component GUID is CADCraft's, except the one Upgrade row below.
        let package_and_components: String = wxs.lines().filter(|l| !l.contains("<Upgrade Id=")).collect();
        for id in CADCRAFT_IDS {
            assert!(!package_and_components.to_ascii_uppercase().contains(id), "{id} is CADCraft's");
        }
        // Earlier DraftCraft versions, which had CADCraft's code, are still replaced: by version,
        // from 1.0.0 (the first release; CADCraft's are 0.x) to 2.2.2 (the last with that code).
        let legacy = &policy["legacyUpgrade"];
        assert_eq!(legacy["code"], CADCRAFT_IDS[0]);
        assert_eq!(attr(&wxs, "<Upgrade ", "Id"), CADCRAFT_IDS[0]);
        let row = &wxs[wxs.find("<Upgrade ").unwrap()..];
        for (name, value) in [("Minimum", &legacy["minimum"]), ("Maximum", &legacy["maximum"])] {
            assert_eq!(attr(row, "<UpgradeVersion ", name), value.as_str().unwrap(), "{name}");
        }
        assert_eq!(attr(row, "<UpgradeVersion ", "IncludeMinimum"), "yes");
        assert_eq!(attr(row, "<UpgradeVersion ", "IncludeMaximum"), "yes");
        let (min, max) = (version(attr(row, "<UpgradeVersion ", "Minimum")), version(attr(row, "<UpgradeVersion ", "Maximum")));
        assert!(min >= (1, 0, 0), "CADCraft releases are 0.x and must never match");
        assert_eq!(max, (2, 2, 2));
    }
}
