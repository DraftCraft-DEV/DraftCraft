//! `cargo xtask upstream-sync`: bring CADCraft's (storytold/cadcraft) changes since our fork into
//! DraftCraft without giving up anything of ours (`docs/upstream-sync/model-sync-session.md`).
//!
//! We share no git history with upstream, so the merge base is built from snapshots: their tree at
//! the fork (`forkBase`, or an area's watermark) and at a target, both renamed with our rules
//! (`docs/upstream-sync/rules.json`). Each file is merged with `git merge-file`, which applies only
//! what upstream changed between the two onto our file. Our own files (`owned`) are never written,
//! a file upstream deleted is never deleted here, and nothing is written on `main`.
//!
//! - `rules`: check and print the rules.
//! - `rename <file>`: print a file renamed with the rules (to see what a port will look like).
//! - `commits --from A --to B [--area X]`: upstream's commits in the range, marked when the ledger has them.
//! - `merge --from A --to B [--area X] [--path P]... [--write] [--json FILE]`: the per-file merge table;
//!   `--write` writes the merged files into the work tree (never on `main` or `3D`).
//! - `vendor <sha> [--area X | --all]`: a renamed snapshot of upstream on the never-merged
//!   `vendor/cadcraft` branch (`git fast-import`; the work tree and our branches are not touched).
//! - `check` (also a `cargo xtask ci` step): the rules and the ledger parse, no conflict markers are
//!   left anywhere, and no upstream name is left in `crates/` or `apps/` outside protected strings.
//!
//! Upstream's checkout comes from `--upstream DIR`, else `$DRAFTCRAFT_UPSTREAM_DIR`, else `../cadcraft`.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const RULES: &str = "docs/upstream-sync/rules.json";
const LEDGER: &str = "docs/upstream-sync/ledger.tsv";
const LEDGER_COLUMNS: [&str; 7] = ["upstream_sha", "date", "area", "class", "disposition", "our_pr", "reason"];
const DISPOSITIONS: [&str; 4] = ["PULLED", "ADAPTED", "SKIPPED", "DEFERRED"];
/// The branch upstream snapshots go to; never merged into ours.
const VENDOR_REF: &str = "refs/heads/vendor/cadcraft";
/// Branches the merge never writes on.
const PROTECTED_BRANCHES: [&str; 2] = ["main", "3D"];
/// Marks a protected string while the renaming runs (private-use characters).
const HOLD: (char, char) = ('\u{E000}', '\u{E001}');

pub fn run(root: &Path, args: &[&str]) -> Result<(), String> {
    let rules = Rules::load(root)?;
    let opts = Opts::parse(args)?;
    match opts.positional.first().map(String::as_str) {
        Some("rules") => {
            rules.validate()?;
            println!("{}", rules.describe());
            Ok(())
        }
        Some("rename") => {
            let file = opts.positional.get(1).ok_or("usage: cargo xtask upstream-sync rename <file>")?;
            let text = std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
            print!("{}", rules.rename(&text)?);
            Ok(())
        }
        Some("commits") => commits(root, &rules, &opts),
        Some("merge") => merge(root, &rules, &opts),
        Some("vendor") => vendor(root, &rules, &opts),
        Some("check") => check(root, &rules),
        _ => Err("usage: cargo xtask upstream-sync <rules|rename|commits|merge|vendor|check> (see xtask/src/upstream_sync.rs)".into()),
    }
}

/// The `check` step of `cargo xtask ci`.
pub fn ci_check(root: &Path) -> Result<(), String> {
    check(root, &Rules::load(root)?)
}

// ---------------------------------------------------------------- rules

#[derive(Debug, Default)]
pub struct Rules {
    pub fork_base: String,
    pub watermarks: BTreeMap<String, String>,
    pub rename: Vec<(String, String)>,
    pub protected: Vec<String>,
    pub forbidden: Vec<String>,
    pub deny: Vec<String>,
    pub flag: Vec<String>,
    pub areas: BTreeMap<String, Vec<String>>,
    pub owned: Vec<String>,
    pub scan: Vec<String>,
}

impl Rules {
    fn load(root: &Path) -> Result<Rules, String> {
        let path = root.join(RULES);
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        Rules::parse(&text)
    }

    pub fn parse(text: &str) -> Result<Rules, String> {
        let v: serde_json::Value = serde_json::from_str(text).map_err(|e| format!("{RULES}: {e}"))?;
        let strings = |key: &str| -> Result<Vec<String>, String> {
            match v.get(key) {
                None => Ok(Vec::new()),
                Some(a) => a
                    .as_array()
                    .ok_or(format!("{RULES}: `{key}` is not a list"))?
                    .iter()
                    .map(|s| s.as_str().map(str::to_string).ok_or(format!("{RULES}: `{key}` holds a non-string")))
                    .collect(),
            }
        };
        let mut rename = Vec::new();
        for pair in v.get("rename").and_then(|r| r.as_array()).ok_or(format!("{RULES}: `rename` is missing"))? {
            match pair.as_array().map(|p| p.as_slice()) {
                Some([a, b]) => match (a.as_str(), b.as_str()) {
                    (Some(a), Some(b)) => rename.push((a.to_string(), b.to_string())),
                    _ => return Err(format!("{RULES}: a `rename` pair holds a non-string")),
                },
                _ => return Err(format!("{RULES}: each `rename` entry is [from, to]")),
            }
        }
        let map = |key: &str| -> Result<BTreeMap<String, serde_json::Value>, String> {
            match v.get(key) {
                None => Ok(BTreeMap::new()),
                Some(m) => Ok(m.as_object().ok_or(format!("{RULES}: `{key}` is not a map"))?.clone().into_iter().collect()),
            }
        };
        let mut watermarks = BTreeMap::new();
        for (k, s) in map("watermarks")? {
            watermarks.insert(k.clone(), s.as_str().ok_or(format!("{RULES}: watermark `{k}` is not a string"))?.to_string());
        }
        let mut areas = BTreeMap::new();
        for (k, list) in map("areas")? {
            let dirs = list
                .as_array()
                .ok_or(format!("{RULES}: area `{k}` is not a list"))?
                .iter()
                .map(|s| s.as_str().map(str::to_string).ok_or(format!("{RULES}: area `{k}` holds a non-string")))
                .collect::<Result<Vec<_>, _>>()?;
            areas.insert(k, dirs);
        }
        let mut protected = strings("protected")?;
        // Longest first, so a longer protected string is set aside before a shorter one inside it.
        protected.sort_by_key(|s| std::cmp::Reverse(s.len()));
        let rules = Rules {
            fork_base: v.get("forkBase").and_then(|s| s.as_str()).ok_or(format!("{RULES}: `forkBase` is missing"))?.to_string(),
            watermarks,
            rename,
            protected,
            forbidden: strings("forbidden")?,
            deny: strings("deny")?,
            flag: strings("flag")?,
            areas,
            owned: strings("owned")?,
            scan: strings("scan")?,
        };
        rules.validate()?;
        Ok(rules)
    }

    fn validate(&self) -> Result<(), String> {
        if !is_sha(&self.fork_base) {
            return Err(format!("{RULES}: forkBase `{}` is not a commit id", self.fork_base));
        }
        for (area, sha) in &self.watermarks {
            if !is_sha(sha) {
                return Err(format!("{RULES}: watermark of `{area}` is not a commit id: {sha}"));
            }
            if !self.areas.contains_key(area) {
                return Err(format!("{RULES}: watermark for unknown area `{area}`"));
            }
        }
        for (from, to) in &self.rename {
            if from.is_empty() {
                return Err(format!("{RULES}: an empty `rename` source"));
            }
            // A rule whose result holds a forbidden name would leave upstream's name behind.
            let low = to.to_ascii_lowercase();
            if let Some(f) = self.forbidden.iter().find(|f| low.contains(&f.to_ascii_lowercase())) {
                return Err(format!("{RULES}: rule `{from}` -> `{to}` leaves `{f}`"));
            }
        }
        if self.rename.is_empty() || self.forbidden.is_empty() {
            return Err(format!("{RULES}: `rename` and `forbidden` must not be empty"));
        }
        Ok(())
    }

    fn describe(&self) -> String {
        let mut s = format!("fork base {}\n", self.fork_base);
        for (a, w) in &self.watermarks {
            s += &format!("watermark {a}: {w}\n");
        }
        for (a, dirs) in &self.areas {
            s += &format!("area {a}: {}\n", dirs.join(", "));
        }
        for (from, to) in &self.rename {
            s += &format!("rename {from} -> {to}\n");
        }
        s += &format!(
            "protected: {}\nowned: {}\ndeny: {}\nflag: {}",
            self.protected.join(" | "),
            self.owned.join(" "),
            self.deny.join(" "),
            self.flag.join(" | ")
        );
        s
    }

    /// Text renamed with our rules; the protected strings are kept as they are.
    pub fn rename(&self, text: &str) -> Result<String, String> {
        if text.contains(HOLD.0) || text.contains(HOLD.1) {
            return Err("the text holds U+E000 or U+E001 (used while renaming); rename it by hand".into());
        }
        let mut s = text.to_string();
        for (i, p) in self.protected.iter().enumerate() {
            s = s.replace(p.as_str(), &format!("{}{i}{}", HOLD.0, HOLD.1));
        }
        for (from, to) in &self.rename {
            s = s.replace(from.as_str(), to);
        }
        for (i, p) in self.protected.iter().enumerate() {
            s = s.replace(&format!("{}{i}{}", HOLD.0, HOLD.1), p);
        }
        Ok(s)
    }

    /// The forbidden names left in `text` once the protected strings are taken out.
    pub fn leftovers(&self, text: &str) -> Vec<String> {
        let mut s = text.to_string();
        for p in &self.protected {
            s = s.replace(p.as_str(), " ");
        }
        let low = s.to_ascii_lowercase();
        self.forbidden.iter().filter(|f| low.contains(&f.to_ascii_lowercase())).cloned().collect()
    }

    pub fn is_owned(&self, path: &str) -> bool {
        self.owned.iter().any(|g| glob(g, path))
    }

    fn dirs(&self, opts: &Opts) -> Result<Vec<String>, String> {
        if !opts.paths.is_empty() {
            return Ok(opts.paths.clone());
        }
        let area = opts.area.as_deref().unwrap_or("model");
        self.areas.get(area).cloned().ok_or(format!("no area `{area}` in {RULES}"))
    }
}

/// `*` matches within one path segment, `**` across segments.
pub fn glob(pattern: &str, path: &str) -> bool {
    fn go(p: &[u8], s: &[u8]) -> bool {
        match p {
            [] => s.is_empty(),
            [b'*', b'*', rest @ ..] => {
                let rest = rest.strip_prefix(b"/").unwrap_or(rest);
                (0..=s.len()).any(|i| go(rest, s.get(i..).unwrap_or_default()))
            }
            [b'*', rest @ ..] => {
                let mut i = 0;
                loop {
                    if go(rest, s.get(i..).unwrap_or_default()) {
                        return true;
                    }
                    match s.get(i) {
                        Some(b'/') | None => return false,
                        Some(_) => i += 1,
                    }
                }
            }
            [c, rest @ ..] => s.first() == Some(c) && go(rest, s.get(1..).unwrap_or_default()),
        }
    }
    go(pattern.as_bytes(), path.as_bytes())
}

/// A path the merge may write: relative, inside the repository, no `..`, no backslash or NUL.
pub fn is_safe_path(p: &str) -> bool {
    !p.is_empty()
        && !p.starts_with('/')
        && !p.contains('\\')
        && !p.contains('\0')
        && !p.contains(':')
        && p.split('/').all(|c| !c.is_empty() && c != "." && c != "..")
}

pub fn is_sha(s: &str) -> bool {
    (7..=40).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_hexdigit())
}

// ---------------------------------------------------------------- options

#[derive(Debug, Default)]
struct Opts {
    positional: Vec<String>,
    upstream: Option<PathBuf>,
    from: Option<String>,
    to: Option<String>,
    area: Option<String>,
    paths: Vec<String>,
    write: bool,
    all: bool,
    json: Option<PathBuf>,
}

impl Opts {
    fn parse(args: &[&str]) -> Result<Opts, String> {
        let mut o = Opts::default();
        let mut it = args.iter();
        while let Some(a) = it.next() {
            let mut value = |name: &str| it.next().map(|s| s.to_string()).ok_or(format!("{name} needs a value"));
            match *a {
                "--upstream" => o.upstream = Some(PathBuf::from(value(a)?)),
                "--from" => o.from = Some(value(a)?),
                "--to" => o.to = Some(value(a)?),
                "--area" => o.area = Some(value(a)?),
                "--path" => o.paths.push(value(a)?),
                "--json" => o.json = Some(PathBuf::from(value(a)?)),
                "--write" => o.write = true,
                "--all" => o.all = true,
                s if s.starts_with("--") => return Err(format!("unknown option {s}")),
                s => o.positional.push(s.to_string()),
            }
        }
        Ok(o)
    }

    fn upstream(&self, root: &Path) -> Result<PathBuf, String> {
        let dir = match (&self.upstream, std::env::var_os("DRAFTCRAFT_UPSTREAM_DIR")) {
            (Some(d), _) => d.clone(),
            (None, Some(d)) => PathBuf::from(d),
            (None, None) => root.join("..").join("cadcraft"),
        };
        let url = git(&dir, &["config", "--get", "remote.origin.url"]).map(|b| String::from_utf8_lossy(&b).trim().to_ascii_lowercase());
        match url {
            Ok(u) if u.trim_end_matches(".git").ends_with("github.com/storytold/cadcraft") => Ok(dir),
            Ok(u) => Err(format!("{} is not a checkout of storytold/cadcraft (origin is {u})", dir.display())),
            Err(e) => Err(format!("no upstream checkout at {} (clone storytold/cadcraft there, or pass --upstream DIR): {e}", dir.display())),
        }
    }

    fn range(&self, rules: &Rules) -> Result<(String, String), String> {
        let area = self.area.as_deref().unwrap_or("model");
        let from = self.from.clone().or_else(|| rules.watermarks.get(area).cloned()).unwrap_or_else(|| rules.fork_base.clone());
        let to = self.to.clone().ok_or("--to <upstream commit> is required (pin one target for the whole sync)")?;
        Ok((from, to))
    }
}

// ---------------------------------------------------------------- git

fn git(dir: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().map_err(|e| format!("git {}: {e}", args.join(" ")))?;
    if out.status.success() { Ok(out.stdout) } else { Err(format!("git {}: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim())) }
}

fn git_text(dir: &Path, args: &[&str]) -> Result<String, String> {
    String::from_utf8(git(dir, args)?).map_err(|_| format!("git {}: output is not UTF-8", args.join(" ")))
}

/// The full commit id, which must exist upstream.
fn resolve(up: &Path, rev: &str) -> Result<String, String> {
    Ok(git_text(up, &["rev-parse", "--verify", &format!("{rev}^{{commit}}")])?.trim().to_string())
}

fn files_at(up: &Path, rev: &str, dirs: &[String]) -> Result<BTreeSet<String>, String> {
    let mut args = vec!["ls-tree", "-r", "--name-only", "-z", rev, "--"];
    args.extend(dirs.iter().map(String::as_str));
    Ok(git(up, &args)?.split(|b| *b == 0).filter(|p| !p.is_empty()).map(|p| String::from_utf8_lossy(p).into_owned()).collect())
}

fn blob(up: &Path, rev: &str, path: &str) -> Result<Vec<u8>, String> {
    git(up, &["cat-file", "blob", &format!("{rev}:{path}")])
}

// ---------------------------------------------------------------- ledger

#[derive(Debug, PartialEq)]
pub struct LedgerRow {
    pub upstream: String,
    pub disposition: String,
}

/// The ledger's rows; `#` lines and blank lines are comments, the first other line is the header.
pub fn parse_ledger(text: &str) -> Result<Vec<LedgerRow>, String> {
    let mut rows = Vec::new();
    let mut header = false;
    for (n, line) in text.lines().enumerate() {
        let n = n + 1;
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let cells: Vec<&str> = line.split('\t').collect();
        if !header {
            if cells != LEDGER_COLUMNS {
                return Err(format!("{LEDGER}:{n}: the header must be {}", LEDGER_COLUMNS.join(" | ")));
            }
            header = true;
            continue;
        }
        let [sha, date, area, class, disposition, pr, reason] = cells.as_slice() else {
            return Err(format!("{LEDGER}:{n}: {} cells, expected {}", cells.len(), LEDGER_COLUMNS.len()));
        };
        let range_ok = match sha.split_once("..") {
            Some((a, b)) => is_sha(a) && is_sha(b),
            None => is_sha(sha),
        };
        if !range_ok {
            return Err(format!("{LEDGER}:{n}: `{sha}` is not a commit id or a range a..b"));
        }
        if chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").is_err() {
            return Err(format!("{LEDGER}:{n}: `{date}` is not a date (YYYY-MM-DD)"));
        }
        if area.is_empty() || class.is_empty() || reason.trim().is_empty() {
            return Err(format!("{LEDGER}:{n}: area, class and reason must not be empty"));
        }
        if !DISPOSITIONS.contains(disposition) {
            return Err(format!("{LEDGER}:{n}: disposition `{disposition}` is not one of {}", DISPOSITIONS.join(", ")));
        }
        if *pr != "-" && !(pr.starts_with('#') && pr.len() > 1 && pr.bytes().skip(1).all(|b| b.is_ascii_digit())) {
            return Err(format!("{LEDGER}:{n}: our_pr must be #N or -"));
        }
        rows.push(LedgerRow { upstream: sha.to_string(), disposition: disposition.to_string() });
    }
    if !header {
        return Err(format!("{LEDGER}: no header line"));
    }
    Ok(rows)
}

fn ledger(root: &Path) -> Result<Vec<LedgerRow>, String> {
    let path = root.join(LEDGER);
    parse_ledger(&std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?)
}

/// Whether a row covers commit `sha` (single rows only; ranges are listed as such).
fn ledger_has(rows: &[LedgerRow], sha: &str) -> bool {
    rows.iter().any(|r| !r.upstream.contains("..") && (sha.starts_with(&r.upstream) || r.upstream.starts_with(sha)))
}

// ---------------------------------------------------------------- commits

fn commits(root: &Path, rules: &Rules, opts: &Opts) -> Result<(), String> {
    let up = opts.upstream(root)?;
    let (from, to) = opts.range(rules)?;
    let (from, to) = (resolve(&up, &from)?, resolve(&up, &to)?);
    let rows = ledger(root)?;
    let mut args = vec![
        "log".to_string(),
        "--no-merges".into(),
        "--reverse".into(),
        "--date=short".into(),
        "--format=%H%x09%ad%x09%s".into(),
        format!("{from}..{to}"),
        "--".into(),
    ];
    args.extend(rules.dirs(opts)?);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let (mut done, mut open) = (0, 0);
    for line in git_text(&up, &args)?.lines() {
        let sha = line.split('\t').next().unwrap_or_default();
        let mark = if ledger_has(&rows, sha) {
            done += 1;
            "ledger"
        } else {
            open += 1;
            "open"
        };
        println!("{mark}\t{line}");
    }
    println!("# {open} open, {done} in the ledger ({from:.10}..{to:.10})");
    Ok(())
}

// ---------------------------------------------------------------- merge

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// Upstream did not change the file in the range.
    Unchanged,
    /// Their change is already in ours.
    AlreadyIn,
    /// Their change applies onto ours with no conflict.
    Clean,
    /// Both sides changed the same lines: resolve in our favour by hand.
    Conflict(u32),
    /// A file upstream added that we don't have.
    New,
    /// Added on both sides since the base.
    BothAdded(u32),
    /// Upstream deleted it; ours is kept.
    DeletedUpstream,
    /// Upstream changed a file we don't have (removed, moved or never taken here).
    MissingHere,
    /// On the ownership list: never written.
    Owned,
    /// Not UTF-8 text: review by hand.
    Binary,
    /// Their change brings in a denied name (their codec crates).
    Denied(String),
}

impl Outcome {
    fn label(&self) -> String {
        match self {
            Outcome::Unchanged => "unchanged".into(),
            Outcome::AlreadyIn => "already in".into(),
            Outcome::Clean => "clean".into(),
            Outcome::Conflict(n) => format!("CONFLICT ({n})"),
            Outcome::New => "NEW (review)".into(),
            Outcome::BothAdded(n) => format!("BOTH ADDED ({n})"),
            Outcome::DeletedUpstream => "deleted upstream (kept)".into(),
            Outcome::MissingHere => "missing here".into(),
            Outcome::Owned => "ours (kept)".into(),
            Outcome::Binary => "binary (by hand)".into(),
            Outcome::Denied(t) => format!("DENIED ({t})"),
        }
    }
}

/// One file's merge: the outcome, what would be written, and the flagged words their change adds.
#[derive(Debug)]
pub struct FileMerge {
    pub outcome: Outcome,
    pub result: Option<String>,
    pub flags: Vec<String>,
    pub leftovers: Vec<String>,
}

/// Merge one file. `base`/`theirs` are upstream's bytes (not yet renamed); `ours` our text.
pub fn merge_file(
    rules: &Rules,
    path: &str,
    base: Option<&[u8]>,
    theirs: Option<&[u8]>,
    ours: Option<&str>,
    scratch: &Path,
) -> Result<FileMerge, String> {
    let done = |outcome| Ok(FileMerge { outcome, result: None, flags: Vec::new(), leftovers: Vec::new() });
    if rules.is_owned(path) {
        return done(Outcome::Owned);
    }
    let text = |b: Option<&[u8]>| -> Result<Option<Option<String>>, String> {
        match b {
            None => Ok(None),
            Some(b) => match std::str::from_utf8(b) {
                Ok(t) => Ok(Some(Some(rules.rename(t)?))),
                Err(_) => Ok(Some(None)),
            },
        }
    };
    let (base, theirs) = (text(base)?, text(theirs)?);
    let (base, theirs) = match (base, theirs) {
        (Some(None), _) | (_, Some(None)) => return done(Outcome::Binary),
        (b, t) => (b.flatten(), t.flatten()),
    };
    if base == theirs {
        return done(Outcome::Unchanged);
    }
    let Some(theirs) = theirs else { return done(Outcome::DeletedUpstream) };
    let had = |words: &[String], t: &Option<String>| -> Vec<String> {
        words.iter().filter(|w| theirs.contains(w.as_str()) && !t.as_deref().is_some_and(|b| b.contains(w.as_str()))).cloned().collect()
    };
    if let Some(term) = had(&rules.deny, &base).into_iter().next() {
        return done(Outcome::Denied(term));
    }
    let flags = had(&rules.flag, &base);
    let (outcome, result) = match (base.as_deref(), ours) {
        (None, None) => (Outcome::New, theirs.clone()),
        (Some(_), None) => return done(Outcome::MissingHere),
        (b, Some(ours)) => {
            let (merged, conflicts) = merge_text(ours, b.unwrap_or_default(), &theirs, scratch)?;
            let outcome = match (b, conflicts) {
                (None, n) => Outcome::BothAdded(n),
                (Some(_), 0) if merged == ours => Outcome::AlreadyIn,
                (Some(_), 0) => Outcome::Clean,
                (Some(_), n) => Outcome::Conflict(n),
            };
            (outcome, merged)
        }
    };
    let leftovers = rules.leftovers(&result);
    Ok(FileMerge { outcome, result: Some(result), flags, leftovers })
}

/// `git merge-file -p --diff3`: the merged text and the number of conflicts.
fn merge_text(ours: &str, base: &str, theirs: &str, scratch: &Path) -> Result<(String, u32), String> {
    std::fs::create_dir_all(scratch).map_err(|e| format!("{}: {e}", scratch.display()))?;
    let files = [("ours", ours), ("base", base), ("theirs", theirs)];
    let mut paths = Vec::new();
    for (name, text) in files {
        let p = scratch.join(format!("{name}.{}", std::process::id()));
        std::fs::write(&p, text).map_err(|e| format!("{}: {e}", p.display()))?;
        paths.push(p);
    }
    let out = Command::new("git")
        .args(["merge-file", "-p", "--diff3", "-L", "ours (DraftCraft)", "-L", "base (upstream at the fork)", "-L", "theirs (upstream)"])
        .args(&paths)
        .output()
        .map_err(|e| format!("git merge-file: {e}"))?;
    for p in &paths {
        let _ = std::fs::remove_file(p);
    }
    let code = out.status.code().ok_or("git merge-file was stopped by a signal")?;
    if !(0..128).contains(&code) {
        return Err(format!("git merge-file failed: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    let merged = String::from_utf8(out.stdout).map_err(|_| "git merge-file: output is not UTF-8")?;
    Ok((merged, u32::try_from(code).unwrap_or(0)))
}

fn current_branch(root: &Path) -> Result<String, String> {
    Ok(git_text(root, &["rev-parse", "--abbrev-ref", "HEAD"])?.trim().to_string())
}

fn merge(root: &Path, rules: &Rules, opts: &Opts) -> Result<(), String> {
    let up = opts.upstream(root)?;
    let (from, to) = opts.range(rules)?;
    let (from, to) = (resolve(&up, &from)?, resolve(&up, &to)?);
    let dirs = rules.dirs(opts)?;
    if opts.write {
        let branch = current_branch(root)?;
        if PROTECTED_BRANCHES.contains(&branch.as_str()) || branch == "HEAD" {
            return Err(format!("--write refuses to run on `{branch}`: make a sync branch first (sync/model-<feature>-<date>)"));
        }
    }
    let before = files_at(&up, &from, &dirs)?;
    let after = files_at(&up, &to, &dirs)?;
    let scratch = root.join("target").join("upstream-sync");
    let mut report = Vec::new();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for path in before.union(&after) {
        let ours_path = rules.rename(path)?;
        if !is_safe_path(&ours_path) {
            return Err(format!("refusing upstream path {path:?}: it would land outside the repository"));
        }
        let base = if before.contains(path) { Some(blob(&up, &from, path)?) } else { None };
        let theirs = if after.contains(path) { Some(blob(&up, &to, path)?) } else { None };
        let ours = std::fs::read_to_string(root.join(&ours_path)).ok();
        let m = merge_file(rules, &ours_path, base.as_deref(), theirs.as_deref(), ours.as_deref(), &scratch)?;
        let label = m.outcome.label();
        *counts.entry(label.split(' ').next().unwrap_or_default().to_string()).or_default() += 1;
        if m.outcome != Outcome::Unchanged {
            let mut note = String::new();
            if !m.flags.is_empty() {
                note += &format!(" flags: {}", m.flags.join(", "));
            }
            if !m.leftovers.is_empty() {
                note += &format!(" LEFTOVER NAMES: {}", m.leftovers.join(", "));
            }
            println!("{label:<26} {ours_path}{note}");
        }
        let write = matches!(m.outcome, Outcome::Clean | Outcome::Conflict(_) | Outcome::New | Outcome::BothAdded(_));
        if opts.write
            && write
            && let Some(text) = &m.result
        {
            let dest = root.join(&ours_path);
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
            }
            std::fs::write(&dest, text).map_err(|e| format!("{}: {e}", dest.display()))?;
        }
        report.push(serde_json::json!({"path": ours_path, "upstreamPath": path, "outcome": label, "flags": m.flags, "leftovers": m.leftovers}));
    }
    let summary: Vec<String> = counts.iter().map(|(k, n)| format!("{n} {k}")).collect();
    println!(
        "# {from:.10}..{to:.10} over {}: {}{}",
        dirs.join(" "),
        summary.join(", "),
        if opts.write { " (written)" } else { " (dry run; --write to write)" }
    );
    if let Some(json) = &opts.json {
        let doc = serde_json::json!({"from": from, "to": to, "dirs": dirs, "files": report});
        let text = serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?;
        std::fs::write(json, text).map_err(|e| format!("{}: {e}", json.display()))?;
    }
    Ok(())
}

// ---------------------------------------------------------------- vendor

fn vendor(root: &Path, rules: &Rules, opts: &Opts) -> Result<(), String> {
    let up = opts.upstream(root)?;
    let rev = opts.positional.get(1).ok_or("usage: cargo xtask upstream-sync vendor <sha> [--area X | --all]")?;
    let sha = resolve(&up, rev)?;
    let dirs = if opts.all { Vec::new() } else { rules.dirs(opts)? };
    let mut args = vec!["ls-tree", "-r", "-z", sha.as_str(), "--"];
    args.extend(dirs.iter().map(String::as_str));
    let listing = git(&up, &args)?;
    let time = git_text(&up, &["log", "-1", "--format=%ct", &sha])?.trim().to_string();
    let parent = git(root, &["rev-parse", "--verify", "--quiet", VENDOR_REF]).ok();
    let mut stream: Vec<u8> = Vec::new();
    let message = format!(
        "Upstream snapshot storytold/cadcraft@{sha}, renamed by {RULES}\n\nScope: {}\n",
        if dirs.is_empty() { "whole tree".to_string() } else { dirs.join(" ") }
    );
    stream.extend(
        format!("commit {VENDOR_REF}\ncommitter DraftCraft upstream-sync <upstream-sync@invalid> {time} +0000\ndata {}\n{message}", message.len())
            .as_bytes(),
    );
    if parent.is_some() {
        stream.extend(format!("from {VENDOR_REF}^0\n").as_bytes());
    }
    stream.extend(b"deleteall\n");
    let mut n = 0usize;
    for entry in listing.split(|b| *b == 0).filter(|e| !e.is_empty()) {
        let entry = String::from_utf8_lossy(entry);
        let Some((meta, path)) = entry.split_once('\t') else { continue };
        let mut meta = meta.split(' ');
        let (Some(mode), Some(kind), Some(oid)) = (meta.next(), meta.next(), meta.next()) else { continue };
        if kind != "blob" {
            continue;
        }
        let bytes = git(&up, &["cat-file", "blob", oid])?;
        let bytes = match std::str::from_utf8(&bytes) {
            Ok(t) => rules.rename(t)?.into_bytes(),
            Err(_) => bytes,
        };
        let path = rules.rename(path)?;
        if !is_safe_path(&path) || path.contains('\n') || path.contains('"') {
            return Err(format!("upstream path needs quoting: {path:?}"));
        }
        stream.extend(format!("M {mode} inline {path}\ndata {}\n", bytes.len()).as_bytes());
        stream.extend(&bytes);
        stream.push(b'\n');
        n += 1;
    }
    let mut child = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["fast-import", "--quiet"])
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| format!("git fast-import: {e}"))?;
    child.stdin.take().ok_or("git fast-import: no stdin")?.write_all(&stream).map_err(|e| format!("git fast-import: {e}"))?;
    let status = child.wait().map_err(|e| format!("git fast-import: {e}"))?;
    if !status.success() {
        return Err(format!("git fast-import exited with {status}"));
    }
    println!("{VENDOR_REF}: storytold/cadcraft@{sha:.10}, {n} files renamed");
    Ok(())
}

// ---------------------------------------------------------------- check

fn check(root: &Path, rules: &Rules) -> Result<(), String> {
    let mut problems = Vec::new();
    let rows = ledger(root)?;
    // Conflict markers anywhere in text files, new ones not yet added included (`--untracked`
    // still skips ignored paths such as `target/`): the gate runs before the commit that adds them.
    let markers = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["grep", "--untracked", "-n", "-I", "-E", r"^(<<<<<<<|>>>>>>>|\|\|\|\|\|\|\|)( |$)"])
        .output()
        .map_err(|e| format!("git grep: {e}"))?;
    for line in String::from_utf8_lossy(&markers.stdout).lines() {
        problems.push(format!("conflict marker: {line}"));
    }
    // Upstream's names left in our code, outside protected strings.
    let mut args = vec!["grep".to_string(), "--untracked".into(), "-n".into(), "-I".into(), "-i".into(), "-F".into()];
    for f in &rules.forbidden {
        args.push("-e".into());
        args.push(f.clone());
    }
    args.push("--".into());
    args.extend(rules.scan.iter().cloned());
    let out = Command::new("git").arg("-C").arg(root).args(&args).output().map_err(|e| format!("git grep: {e}"))?;
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let text = line.splitn(3, ':').nth(2).unwrap_or(line);
        if !rules.leftovers(text).is_empty() {
            problems.push(format!("upstream name left: {line}"));
        }
    }
    if problems.is_empty() {
        println!("upstream-sync: rules and ledger ({} rows) parse; no conflict markers; no upstream names in {}", rows.len(), rules.scan.join(", "));
        Ok(())
    } else {
        for p in &problems {
            eprintln!("  {p}");
        }
        Err(format!("upstream-sync check: {} problem(s)", problems.len()))
    }
}

#[cfg(test)]
mod tests;
