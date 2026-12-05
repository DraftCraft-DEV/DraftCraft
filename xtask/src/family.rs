//! `cargo xtask family`: checks that this repository's `packaging/dev-family.json` says the same as
//! the copy in every sibling repository. Each app keeps a copy of the table so its own guard runs
//! offline; this is what keeps the copies from drifting (a row added to one and forgotten in
//! another would let two apps share an identity without any guard noticing).
//!
//! `cargo xtask family` fetches the siblings' copies listed under `copies` with `gh api` (their
//! default branch). `cargo xtask family --against FILE...` compares with local files instead, for
//! branches that are not merged yet. The `self` entry and the prose of `about` differ per
//! repository and are ignored; the `apps`, `retired` and `copies` entries must be equal.

use std::path::Path;

use serde_json::Value;

const FILE: &str = "packaging/dev-family.json";
const COMPARED: [&str; 5] = ["apps", "retired", "copies", "devApps", "otherApps"];

pub fn run(root: &Path, args: &[&str]) -> Result<(), String> {
    let mine = read(&root.join(FILE))?;
    let me = mine["self"].as_str().ok_or("dev-family.json has no `self`")?.to_string();
    let mut others: Vec<(String, Value)> = Vec::new();
    if args.first() == Some(&"--against") {
        if args.len() < 2 {
            return Err("--against needs at least one file".into());
        }
        for path in &args[1..] {
            others.push(((*path).to_string(), read(Path::new(path))?));
        }
    } else if let Some(unknown) = args.first() {
        return Err(format!("unknown argument `{unknown}`; use `family` or `family --against FILE...`"));
    } else {
        let copies = mine["copies"].as_object().ok_or("dev-family.json has no `copies`")?;
        for (app, repo) in copies {
            if *app == me {
                continue;
            }
            let repo = repo.as_str().ok_or_else(|| format!("copies.{app} is not a repository name"))?;
            match fetch(repo)? {
                Some(value) => others.push((format!("{repo} ({app})"), value)),
                None => println!("{repo}: no {FILE} on its default branch yet, skipped"),
            }
        }
    }
    let mut failed = false;
    for (name, other) in &others {
        let differences = differences(&mine, other);
        if differences.is_empty() {
            println!("{name}: same table");
        } else {
            failed = true;
            println!("{name}: differs from this repository's {FILE}:");
            for d in differences {
                println!("  {d}");
            }
        }
    }
    if failed {
        return Err(format!("the copies of {FILE} disagree: make them equal in the same change (docs/app-identity.md)"));
    }
    Ok(())
}

fn read(path: &Path) -> Result<Value, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// The sibling's file from its default branch, or `None` when it has none yet.
fn fetch(repo: &str) -> Result<Option<Value>, String> {
    let out = std::process::Command::new("gh")
        .args(["api", "-H", "Accept: application/vnd.github.raw+json", &format!("repos/{repo}/contents/{FILE}")])
        .output()
        .map_err(|e| format!("could not run `gh` to read {repo}: {e}"))?;
    if !out.status.success() {
        let why = String::from_utf8_lossy(&out.stderr);
        if why.contains("404") || why.contains("Not Found") {
            return Ok(None);
        }
        return Err(format!("reading {repo}: {}", why.trim()));
    }
    serde_json::from_slice(&out.stdout).map(Some).map_err(|e| format!("{repo}: {FILE} is not JSON: {e}"))
}

/// Lists of strings compare as sets: the order of values in a row means nothing.
fn normalize(value: &Value) -> Value {
    match value {
        Value::Array(items) if items.iter().all(Value::is_string) => {
            let mut strings: Vec<&str> = items.iter().filter_map(Value::as_str).collect();
            strings.sort_unstable();
            Value::Array(strings.into_iter().map(|s| Value::String(s.to_string())).collect())
        }
        Value::Array(items) => Value::Array(items.iter().map(normalize).collect()),
        Value::Object(map) => Value::Object(map.iter().map(|(k, v)| (k.clone(), normalize(v))).collect()),
        other => other.clone(),
    }
}

/// What differs between two copies, one line each; empty when they agree.
fn differences(a: &Value, b: &Value) -> Vec<String> {
    let mut out = Vec::new();
    for key in COMPARED {
        let (x, y) = (normalize(&a[key]), normalize(&b[key]));
        if x == y {
            continue;
        }
        match (x.as_object(), y.as_object()) {
            (Some(x), Some(y)) => {
                for name in x.keys().chain(y.keys()).collect::<std::collections::BTreeSet<_>>() {
                    match (x.get(name), y.get(name)) {
                        (Some(_), None) => out.push(format!("{key}.{name} is only in this repository")),
                        (None, Some(_)) => out.push(format!("{key}.{name} is only in the other copy")),
                        (Some(p), Some(q)) if p != q => match (p.as_object(), q.as_object()) {
                            (Some(p), Some(q)) => {
                                for kind in p.keys().chain(q.keys()).collect::<std::collections::BTreeSet<_>>() {
                                    if p.get(kind) != q.get(kind) {
                                        out.push(format!("{key}.{name}.{kind}: {} here, {} there", show(p.get(kind)), show(q.get(kind))));
                                    }
                                }
                            }
                            _ => out.push(format!("{key}.{name} differs")),
                        },
                        _ => {}
                    }
                }
            }
            _ => out.push(format!("{key} differs")),
        }
    }
    out
}

fn show(value: Option<&Value>) -> String {
    value.map_or_else(|| "nothing".to_string(), Value::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn table() -> Value {
        json!({
            "self": "draftcraft",
            "about": "one",
            "apps": {"draftcraft": {"linuxPackages": ["draftcraft"], "windowsUpgradeCodes": ["A", "B"]}, "steelcraft": {"linuxPackages": ["steelcraft"]}},
            "retired": [{"app": "draftcraft", "windowsUpgradeCode": "C"}],
            "copies": {"draftcraft": "DraftCraft-DEV/DraftCraft", "steelcraft": "DraftCraft-DEV/SteelCraft"}
        })
    }

    #[test]
    fn the_same_table_agrees_whatever_its_self_prose_and_order() {
        let mut other = table();
        other["self"] = json!("steelcraft");
        other["about"] = json!("another sentence");
        other["apps"]["draftcraft"]["windowsUpgradeCodes"] = json!(["B", "A"]);
        assert!(differences(&table(), &other).is_empty());
    }

    #[test]
    fn a_row_added_to_one_copy_only_is_reported() {
        let mut other = table();
        other["apps"]["cadcraft"] = json!({"linuxPackages": ["cadcraft"]});
        assert_eq!(differences(&table(), &other), ["apps.cadcraft is only in the other copy"]);
        assert_eq!(differences(&other, &table()), ["apps.cadcraft is only in this repository"]);
    }

    #[test]
    fn a_changed_value_names_the_app_and_kind() {
        let mut other = table();
        other["apps"]["steelcraft"]["linuxPackages"] = json!(["steel"]);
        assert_eq!(differences(&table(), &other), [r#"apps.steelcraft.linuxPackages: ["steelcraft"] here, ["steel"] there"#]);
    }

    #[test]
    fn retired_codes_and_the_repository_list_are_compared_too() {
        let mut other = table();
        other["retired"] = json!([]);
        other["copies"]["steelcraft"] = json!("somewhere/else");
        assert_eq!(differences(&table(), &other).len(), 2);
    }

    #[test]
    fn every_file_in_the_repository_agrees_with_itself() {
        let mine = read(&crate::root().join(FILE)).unwrap();
        assert!(differences(&mine, &mine).is_empty());
        let copies = mine["copies"].as_object().unwrap();
        assert!(copies.contains_key(mine["self"].as_str().unwrap()), "this repository lists itself under `copies`");
    }

    #[test]
    fn unknown_arguments_and_an_empty_against_are_refused() {
        assert!(run(&crate::root(), &["--against"]).is_err());
        assert!(run(&crate::root(), &["--nope"]).is_err());
    }
}
