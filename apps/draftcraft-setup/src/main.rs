//! DraftCraft's Windows setup, `draftcraft-windows-<arch>-setup.exe`: the installer (the MSI built
//! from `packaging/windows/draftcraft.wxs`) inside one program.
//!
//! Run by a person, it unpacks the MSI to a temporary folder and opens its wizard (for this account or
//! everyone, the desktop shortcut). Run by DraftCraft's Update Now (`crates/ui-egui/src/self_update.rs`),
//! it updates the installed copy without questions:
//!
//! ```text
//! draftcraft-setup.exe /passive --scope user|machine --after <pid> --relaunch <DraftCraft.exe>
//! ```
//!
//! waits for that DraftCraft (`--after`) to quit, so no file is in use, installs over it in the same
//! context (`ALLUSERS=1` for everyone, as the MSI's install policy asks), then starts DraftCraft again,
//! whether the update went through or was cancelled. The exit code is msiexec's.
//!
//! Options: `/passive` (progress bar only), `/quiet` (nothing shown), `/log <file>` (msiexec's
//! verbose log), `--scope`, `--after`, `--relaunch`.
#![cfg_attr(windows, windows_subsystem = "windows")]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

/// The installer, put here by `build.rs`; empty in a build made without one.
#[cfg_attr(not(windows), allow(dead_code))]
static MSI: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/draftcraft.msi"));

/// How much of the installer is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Ui {
    /// The wizard.
    #[default]
    Full,
    /// A progress bar, no questions.
    Passive,
    /// Nothing.
    Quiet,
}

/// Who the copy being updated is installed for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scope {
    User,
    Machine,
}

/// What the command line asked for.
#[derive(Debug, Default, PartialEq)]
struct Options {
    ui: Ui,
    scope: Option<Scope>,
    after: Option<u32>,
    relaunch: Option<PathBuf>,
    log: Option<PathBuf>,
}

const USAGE: &str =
    "DraftCraft Setup\n\nOptions:\n  /passive   show only a progress bar\n  /quiet     show nothing\n  /log FILE  write the installer's log to FILE";

/// Read the command line (without the program's name).
fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Options, String> {
    let mut o = Options::default();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let flag = arg.to_string_lossy().to_ascii_lowercase();
        let mut value = |what: &str| args.next().ok_or_else(|| format!("{what} needs a value"));
        match flag.trim_start_matches(['/', '-']) {
            "passive" | "qb" => o.ui = Ui::Passive,
            "quiet" | "qn" | "q" | "silent" => o.ui = Ui::Quiet,
            "log" | "l*v" => o.log = Some(PathBuf::from(value(&flag)?)),
            "after" => {
                let v = value(&flag)?;
                let pid = v.to_str().and_then(|s| s.trim().parse::<u32>().ok()).ok_or("--after needs a process id")?;
                o.after = Some(pid);
            }
            "relaunch" => o.relaunch = Some(PathBuf::from(value(&flag)?)),
            "scope" => {
                o.scope = match value(&flag)?.to_string_lossy().to_ascii_lowercase().as_str() {
                    "user" => Some(Scope::User),
                    "machine" => Some(Scope::Machine),
                    other => return Err(format!("--scope is user or machine, not {other}")),
                }
            }
            "?" | "h" | "help" => return Err(USAGE.to_string()),
            _ => return Err(format!("unknown option {}\n\n{USAGE}", arg.to_string_lossy())),
        }
    }
    Ok(o)
}

/// msiexec's arguments for installing `msi` as `o` asks.
fn msiexec_args(msi: &Path, o: &Options) -> Vec<OsString> {
    let mut a: Vec<OsString> = vec!["/i".into(), msi.as_os_str().to_owned()];
    match o.ui {
        Ui::Full => {}
        Ui::Passive => a.extend(["/passive".into(), "/norestart".into()]),
        Ui::Quiet => a.extend(["/qn".into(), "/norestart".into()]),
    }
    // For this account the policy leaves ALLUSERS unset; for everyone a silent update passes ALLUSERS=1
    // (packaging/windows/INSTALLATION.md), or it would install a second copy beside the first.
    if o.scope == Some(Scope::Machine) {
        a.push("ALLUSERS=1".into());
    }
    if let Some(log) = &o.log {
        a.push("/l*v".into());
        a.push(log.as_os_str().to_owned());
    }
    a
}

// TEMPORARY folder move (added 2027-01-01): remove after a few releases.
// The MSI (packaging/windows/install-policy.wxi) moves a copy sitting exactly in the old default folder
// to the DEV suite folder. The setup only follows it: it starts DraftCraft from where it now is, and
// removes the old default folders when the update left them empty.

#[cfg_attr(not(windows), allow(dead_code))]
/// Where the default folders sit: `%LOCALAPPDATA%` for one account, Program Files for everyone.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Roots {
    local_app_data: PathBuf,
    program_files: PathBuf,
}

#[cfg_attr(not(windows), allow(dead_code))]
impl Roots {
    fn base(&self, scope: Scope) -> PathBuf {
        match scope {
            Scope::User => self.local_app_data.join("Programs"),
            Scope::Machine => self.program_files.clone(),
        }
    }

    /// The default folder before 2027-01-01: `...\DraftCraft\DraftCraft`.
    fn old_default(&self, scope: Scope) -> PathBuf {
        self.base(scope).join("DraftCraft").join("DraftCraft")
    }

    /// The default folder now: `...\DEV\DraftCraft`.
    fn new_default(&self, scope: Scope) -> PathBuf {
        self.base(scope).join("DEV").join("DraftCraft")
    }
}

/// Two Windows folder paths name the same folder: case and `/` or `\` separators aside, with or
/// without a trailing separator.
#[cfg_attr(not(windows), allow(dead_code))]
fn same_folder(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| p.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase();
    norm(a) == norm(b)
}

/// The folder an update installs into for a copy remembered in `dir`: the new default when `dir` is
/// exactly the old default for its scope, else `dir` itself (a folder someone chose stays).
// The rule the MSI applies (CraftMoveUserDefault, CraftMoveMachineDefault), kept here so it is unit-tested;
// check-install-policy.ps1 runs the same cases against the compiled package.
#[allow(dead_code)]
fn folder_after_update(dir: &Path, scope: Scope, roots: &Roots) -> PathBuf {
    if same_folder(dir, &roots.old_default(scope)) { roots.new_default(scope) } else { dir.to_path_buf() }
}

/// The folders to remove, innermost first, when the copy that ran from `exe` sat in the old default
/// folder: that folder and the old `DraftCraft` suite folder. Each is removed only if empty.
#[cfg_attr(not(windows), allow(dead_code))]
fn old_folders_to_remove(exe: &Path, scope: Scope, roots: &Roots) -> Vec<PathBuf> {
    let Some(dir) = exe.parent() else { return Vec::new() };
    if !same_folder(dir, &roots.old_default(scope)) {
        return Vec::new();
    }
    let old = roots.old_default(scope);
    let suite = old.parent().map(Path::to_path_buf);
    std::iter::once(old).chain(suite).collect()
}

/// The default value in `reg query ... /ve` output: the text after `REG_SZ` (or `REG_EXPAND_SZ`),
/// without quotes.
#[cfg_attr(not(windows), allow(dead_code))]
fn reg_default_value(output: &str) -> Option<PathBuf> {
    output.lines().find_map(|line| {
        let (_, rest) = line.split_once("REG_SZ").or_else(|| line.split_once("REG_EXPAND_SZ"))?;
        let value = rest.trim().trim_matches('"').trim();
        (!value.is_empty()).then(|| PathBuf::from(value))
    })
}
// End of TEMPORARY folder move.

/// Whether `tasklist`'s CSV output lists the process `pid`.
#[cfg_attr(not(windows), allow(dead_code))]
fn lists_process(tasklist_csv: &str, pid: u32) -> bool {
    let quoted = format!("\"{pid}\"");
    tasklist_csv.lines().any(|line| line.split(',').nth(1).is_some_and(|field| field.trim() == quoted))
}

#[cfg(not(windows))]
fn main() {
    let _ = (parse(std::env::args_os().skip(1)), msiexec_args(Path::new(""), &Options::default()), OsStr::new(""));
    eprintln!("DraftCraft Setup installs DraftCraft on Windows only.");
    std::process::exit(1);
}

#[cfg(windows)]
fn main() {
    std::process::exit(windows::run());
}

#[cfg(windows)]
mod windows {
    use super::{MSI, Options, OsStr, Path, PathBuf, Roots, Scope, Ui, lists_process, msiexec_args, old_folders_to_remove, parse, reg_default_value};
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    use std::time::{Duration, Instant};

    /// Start a console tool without flashing a console window.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    /// The longest wait for DraftCraft to quit before installing anyway.
    const MAX_WAIT: Duration = Duration::from_secs(120);
    /// msiexec's exit code for a bad command line.
    const BAD_ARGUMENTS: i32 = 87;

    pub fn run() -> i32 {
        let o = match parse(std::env::args_os().skip(1)) {
            Ok(o) => o,
            Err(e) => {
                tell(Ui::Full, &e);
                return BAD_ARGUMENTS;
            }
        };
        if MSI.is_empty() {
            tell(o.ui, "This setup was built without the DraftCraft installer inside.");
            return 1;
        }
        if let Some(pid) = o.after {
            wait_for_exit(pid);
        }
        let code = install(&o).unwrap_or_else(|e| {
            tell(o.ui, &e);
            1
        });
        if let (Some(old), Some(scope)) = (o.relaunch.as_deref(), o.scope) {
            remove_empty_old_folders(old, scope);
        }
        if let Some(app) = relaunch_target(&o) {
            let _ = Command::new(app).spawn();
        }
        code
    }

    // TEMPORARY folder move (added 2027-01-01): remove after a few releases.

    /// The DraftCraft to start again: the one asked for, or, when the update moved it out of the old
    /// default folder, the one the installer now registers in `App Paths` for the same scope.
    fn relaunch_target(o: &Options) -> Option<PathBuf> {
        let asked = o.relaunch.as_deref()?;
        if asked.is_file() {
            return Some(asked.to_path_buf());
        }
        let root = match o.scope? {
            Scope::User => "HKCU",
            Scope::Machine => "HKLM",
        };
        let key = format!(r"{root}\Software\Microsoft\Windows\CurrentVersion\App Paths\draftcraft.exe");
        // An x86 build installed for everyone registers under WOW6432Node, so try both views.
        ["/reg:64", "/reg:32"].into_iter().find_map(|view| {
            let out = Command::new("reg").args(["query", &key, "/ve", view]).creation_flags(CREATE_NO_WINDOW).output().ok()?;
            if !out.status.success() {
                return None;
            }
            reg_default_value(&String::from_utf8_lossy(&out.stdout)).filter(|p| p.is_file())
        })
    }

    /// Remove the old default folder and the old `DraftCraft` suite folder, if the copy that ran
    /// from `old_exe` sat exactly there and they are now empty. `remove_dir` never removes a folder
    /// with anything in it (a portable copy of another app, say); a folder it can't remove stays.
    ///
    /// For an everyone install this setup isn't elevated (msiexec elevates on its own), so removing
    /// the Program Files folders fails here and they are left alone; Windows Installer already
    /// removes the empty folders it created when it uninstalls the old copy. This removal mainly
    /// helps one-account installs and leftover suite folders.
    fn remove_empty_old_folders(old_exe: &Path, scope: Scope) {
        // The MSI's ProgramFiles6432Folder is the 64-bit Program Files for a 64-bit package and
        // Program Files (x86) for an x86 one; this setup is built for the same architecture.
        let programs = if cfg!(target_pointer_width = "64") {
            std::env::var_os("ProgramW6432").or_else(|| std::env::var_os("ProgramFiles"))
        } else {
            std::env::var_os("ProgramFiles(x86)").or_else(|| std::env::var_os("ProgramFiles"))
        };
        let (Some(local), Some(programs)) = (std::env::var_os("LOCALAPPDATA"), programs) else {
            return;
        };
        let roots = Roots { local_app_data: PathBuf::from(local), program_files: PathBuf::from(programs) };
        if old_exe.is_file() {
            return;
        }
        for dir in old_folders_to_remove(old_exe, scope, &roots) {
            if std::fs::remove_dir(&dir).is_err() {
                break;
            }
        }
    }
    // End of TEMPORARY folder move.

    /// Unpack the installer, run it, clean up; msiexec's exit code.
    fn install(o: &Options) -> Result<i32, String> {
        let dir = std::env::temp_dir().join(format!("DraftCraft-setup-{}", std::process::id()));
        std::fs::create_dir_all(&dir).map_err(|e| format!("Couldn't create {} ({e}).", dir.display()))?;
        let msi = dir.join("DraftCraft.msi");
        let ran = std::fs::write(&msi, MSI).map_err(|e| format!("Couldn't unpack the installer to {} ({e}).", msi.display())).and_then(|()| {
            Command::new(msiexec()).args(msiexec_args(&msi, o)).status().map_err(|e| format!("Couldn't start Windows Installer ({e})."))
        });
        let _ = std::fs::remove_dir_all(&dir);
        Ok(ran?.code().unwrap_or(1))
    }

    /// Windows Installer, from the system folder rather than whatever `msiexec` the PATH finds first.
    fn msiexec() -> PathBuf {
        std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from("msiexec.exe"), |root| Path::new(&root).join("System32").join("msiexec.exe"))
    }

    /// Wait until process `pid` has ended, at most [`MAX_WAIT`].
    fn wait_for_exit(pid: u32) {
        let start = Instant::now();
        while start.elapsed() < MAX_WAIT {
            let out = Command::new("tasklist")
                .args([OsStr::new("/FI"), OsStr::new(&format!("PID eq {pid}")), OsStr::new("/FO"), OsStr::new("CSV"), OsStr::new("/NH")])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
            match out {
                Ok(out) if out.status.success() => {
                    if !lists_process(&String::from_utf8_lossy(&out.stdout), pid) {
                        return;
                    }
                }
                // No tasklist: give DraftCraft a moment to close, then go ahead.
                _ => {
                    std::thread::sleep(Duration::from_secs(3));
                    return;
                }
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    }

    /// Show a message, unless the run is quiet.
    fn tell(ui: Ui, message: &str) {
        if ui == Ui::Quiet {
            return;
        }
        let _ = rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("DraftCraft Setup")
            .set_description(message)
            .set_buttons(rfd::MessageButtons::Ok)
            .show();
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn args(list: &[&str]) -> Vec<OsString> {
        list.iter().map(OsString::from).collect()
    }

    #[test]
    fn a_double_click_opens_the_wizard() {
        let o = parse(args(&[])).unwrap();
        assert_eq!(o, Options::default());
        assert_eq!(msiexec_args(Path::new("C:/t/DraftCraft.msi"), &o), args(&["/i", "C:/t/DraftCraft.msi"]));
    }

    #[test]
    fn an_update_for_everyone_installs_silently_in_the_same_context() {
        let o = parse(args(&[
            "/passive",
            "--scope",
            "machine",
            "--after",
            "4242",
            "--relaunch",
            "C:/Program Files/DraftCraft/DraftCraft/draftcraft.exe",
        ]))
        .unwrap();
        assert_eq!(o.ui, Ui::Passive);
        assert_eq!(o.after, Some(4242));
        assert_eq!(o.relaunch.as_deref(), Some(Path::new("C:/Program Files/DraftCraft/DraftCraft/draftcraft.exe")));
        assert_eq!(msiexec_args(Path::new("x.msi"), &o), args(&["/i", "x.msi", "/passive", "/norestart", "ALLUSERS=1"]));
    }

    #[test]
    fn an_update_for_one_account_leaves_allusers_unset() {
        let o = parse(args(&["-PASSIVE", "--scope", "User", "/log", "C:/t/log.txt"])).unwrap();
        assert_eq!(msiexec_args(Path::new("x.msi"), &o), args(&["/i", "x.msi", "/passive", "/norestart", "/l*v", "C:/t/log.txt"]));
        let quiet = parse(args(&["/qn"])).unwrap();
        assert_eq!(msiexec_args(Path::new("x.msi"), &quiet), args(&["/i", "x.msi", "/qn", "/norestart"]));
    }

    #[test]
    fn a_bad_command_line_is_refused() {
        assert!(parse(args(&["--after"])).is_err());
        assert!(parse(args(&["--after", "-3"])).is_err());
        assert!(parse(args(&["--after", "99999999999"])).is_err());
        assert!(parse(args(&["--scope", "everyone"])).is_err());
        assert!(parse(args(&["/x"])).is_err());
        assert!(parse(args(&["/?"])).unwrap_err().contains("/passive"));
    }

    #[test]
    fn tasklist_output_is_read_by_its_pid_column() {
        let running = "\"draftcraft.exe\",\"4242\",\"Console\",\"1\",\"215,332 K\"\r\n";
        assert!(lists_process(running, 4242));
        assert!(!lists_process(running, 424));
        assert!(!lists_process("INFO: No tasks are running which match the specified criteria.\r\n", 4242));
    }

    fn roots() -> Roots {
        Roots { local_app_data: PathBuf::from(r"C:\Users\me\AppData\Local"), program_files: PathBuf::from(r"C:\Program Files") }
    }

    // Windows paths: backslashes and drive letters only parse as path parts on Windows.
    #[cfg(windows)]
    #[test]
    fn a_copy_in_the_old_default_folder_moves_to_the_dev_folder() {
        let r = roots();
        let user_new = PathBuf::from(r"C:\Users\me\AppData\Local\Programs\DEV\DraftCraft");
        let machine_new = PathBuf::from(r"C:\Program Files\DEV\DraftCraft");
        for old in [
            r"C:\Users\me\AppData\Local\Programs\DraftCraft\DraftCraft\",
            r"c:\users\ME\appdata\local\programs\draftcraft\draftcraft",
            "C:/Users/me/AppData/Local/Programs/DraftCraft/DraftCraft",
        ] {
            assert_eq!(folder_after_update(Path::new(old), Scope::User, &r), user_new, "{old}");
        }
        for old in [r"C:\Program Files\DraftCraft\DraftCraft\", r"C:\PROGRAM FILES\DraftCraft\DraftCraft"] {
            assert_eq!(folder_after_update(Path::new(old), Scope::Machine, &r), machine_new, "{old}");
        }
    }

    #[test]
    fn a_chosen_or_new_folder_is_kept() {
        let r = roots();
        for (dir, scope) in [
            (r"D:\Tools\DraftCraft\", Scope::User),
            (r"C:\Users\me\AppData\Local\Programs\DEV\DraftCraft\", Scope::User),
            (r"C:\Users\me\AppData\Local\Programs\DraftCraft\DraftCraft\Extra", Scope::User),
            (r"E:\CAD\DraftCraft\DraftCraft\", Scope::Machine),
            (r"C:\Program Files\DEV\DraftCraft\", Scope::Machine),
            // The other scope's old default is not this scope's: it stays.
            (r"C:\Program Files\DraftCraft\DraftCraft\", Scope::User),
            (r"C:\Users\me\AppData\Local\Programs\DraftCraft\DraftCraft\", Scope::Machine),
        ] {
            assert_eq!(folder_after_update(Path::new(dir), scope, &r), PathBuf::from(dir), "{dir}");
        }
    }

    // Windows paths: backslashes and drive letters only parse as path parts on Windows.
    #[cfg(windows)]
    #[test]
    fn only_the_exact_old_default_folders_are_offered_for_removal() {
        let r = roots();
        let old = Path::new(r"C:\Users\me\AppData\Local\Programs\DraftCraft\DraftCraft\draftcraft.exe");
        assert_eq!(
            old_folders_to_remove(old, Scope::User, &r),
            [
                PathBuf::from(r"C:\Users\me\AppData\Local\Programs\DraftCraft\DraftCraft"),
                PathBuf::from(r"C:\Users\me\AppData\Local\Programs\DraftCraft")
            ]
        );
        assert_eq!(old_folders_to_remove(Path::new(r"C:\Program Files\DraftCraft\DraftCraft\draftcraft.exe"), Scope::Machine, &r).len(), 2);
        assert!(old_folders_to_remove(old, Scope::Machine, &r).is_empty());
        assert!(old_folders_to_remove(Path::new(r"D:\Tools\DraftCraft\draftcraft.exe"), Scope::User, &r).is_empty());
        assert!(old_folders_to_remove(Path::new(r"C:\Program Files\DEV\DraftCraft\draftcraft.exe"), Scope::Machine, &r).is_empty());
    }

    #[test]
    fn the_app_paths_value_is_read_from_reg_query() {
        let out = "\r\nHKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\App Paths\\draftcraft.exe\r\n    (Default)    REG_SZ    C:\\Users\\me\\AppData\\Local\\Programs\\DEV\\DraftCraft\\draftcraft.exe\r\n\r\n";
        assert_eq!(reg_default_value(out), Some(PathBuf::from(r"C:\Users\me\AppData\Local\Programs\DEV\DraftCraft\draftcraft.exe")));
        assert_eq!(reg_default_value("    (Default)    REG_SZ    \"C:\\x y\\draftcraft.exe\""), Some(PathBuf::from(r"C:\x y\draftcraft.exe")));
        assert_eq!(reg_default_value("    (Default)    REG_SZ    "), None);
        assert_eq!(reg_default_value("ERROR: The system was unable to find the specified registry key or value."), None);
    }
}
