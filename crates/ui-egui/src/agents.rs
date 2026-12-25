//! Connect AI (MCP): AI apps (Claude, Codex, Cursor…) drive DraftCraft through its MCP server.
//!
//! `draftcraft-cli mcp --connect HOST:PORT` bridges an AI app to the running DraftCraft's control
//! channel ([`crate::control`]). That channel used to open only with `--control PORT` on the
//! command line. Tools ▸ Connect AI (MCP) turns it on, on [`PORT`], and keeps it on at every start;
//! it also adds DraftCraft to an AI app's MCP settings in one click. With `--launch` the MCP server
//! opens DraftCraft when it isn't running.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;

use serde_json::{Value, json};

use crate::CadApp;
use crate::control::ControlRequest;

/// The port DraftCraft listens on for AI apps when the switch is on.
pub const PORT: u16 = 7979;

/// The name DraftCraft has in an AI app's list of MCP servers.
pub const SERVER_NAME: &str = "draftcraft";

/// The reply to a control request while the switch is off.
pub const OFF: &str = "DraftCraft's AI connection is off: turn it on in DraftCraft, Tools > Connect AI (MCP)";

/// Opens the control channel on a port (the host app's control server).
pub type Starter = Box<dyn Fn(u16) -> Result<Receiver<ControlRequest>, String>>;

/// The AI connection's state in the running app.
#[derive(Default)]
pub struct State {
    starter: Option<Starter>,
    /// The port the control channel listens on, once it does.
    pub port: Option<u16>,
    /// Opened with `--control`: it answers whatever the switch says.
    pub from_flag: bool,
    /// The last outcome shown in the window: whether it went well, and what to say.
    pub message: Option<(bool, String)>,
}

impl CadApp {
    /// How the app opens its control channel when the AI connection is turned on.
    pub fn set_control_starter(&mut self, starter: Starter) {
        self.agents.starter = Some(starter);
    }

    /// The control channel opened with `--control PORT`.
    pub fn with_control_port(mut self, rx: Receiver<ControlRequest>, port: u16) -> Self {
        self.agents.port = Some(port);
        self.with_control(rx)
    }

    /// Whether the AI connection is switched on (kept across restarts).
    pub fn agents_on(&self) -> bool {
        self.ui.agents
    }
}

/// Listen for AI apps on [`PORT`], unless the control channel is open already.
pub fn start(app: &mut CadApp) -> Result<u16, String> {
    if let Some(port) = app.agents.port {
        return Ok(port);
    }
    let starter = app.agents.starter.as_ref().ok_or_else(|| "this DraftCraft can't listen for AI apps".to_string())?;
    let rx = starter(PORT)?;
    app.control_rx = Some(rx);
    app.agents.port = Some(PORT);
    Ok(PORT)
}

/// Turn the AI connection on or off; the choice is kept for the next start.
pub fn set_on(app: &mut CadApp, on: bool) {
    app.ui.agents = on;
    app.agents.message = None;
    if on && let Err(e) = start(app) {
        app.agents.message = Some((false, crate::tf!("DraftCraft can't listen for AI apps: {error}", error = e)));
    }
}

/// Whether control requests are answered now.
pub fn answering(app: &CadApp) -> bool {
    app.agents.from_flag || app.ui.agents
}

/// An AI app DraftCraft can add itself to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Client {
    ClaudeDesktop,
    Cursor,
    /// OpenAI's Codex (the ChatGPT coding app and CLI), which reads `~/.codex/config.toml`.
    Codex,
}

impl Client {
    pub const ALL: [Client; 3] = [Client::ClaudeDesktop, Client::Cursor, Client::Codex];

    /// The app's own name (not translated).
    pub fn name(self) -> &'static str {
        match self {
            Client::ClaudeDesktop => "Claude Desktop",
            Client::Cursor => "Cursor",
            Client::Codex => "Codex (ChatGPT)",
        }
    }

    /// The file the app reads its MCP servers from, under the user's `home` (and, on Windows, the
    /// roaming `appdata` folder); `codex_home` is `CODEX_HOME` when set.
    pub fn config_file(self, home: &Path, appdata: Option<&Path>, codex_home: Option<&Path>) -> Option<PathBuf> {
        match self {
            Client::ClaudeDesktop if cfg!(target_os = "macos") => Some(home.join("Library/Application Support/Claude/claude_desktop_config.json")),
            Client::ClaudeDesktop if cfg!(windows) => appdata.map(|a| a.join("Claude").join("claude_desktop_config.json")),
            Client::ClaudeDesktop => Some(home.join(".config/Claude/claude_desktop_config.json")),
            Client::Cursor => Some(home.join(".cursor").join("mcp.json")),
            Client::Codex => Some(codex_home.map_or_else(|| home.join(".codex"), Path::to_path_buf).join("config.toml")),
        }
    }
}

/// The program and arguments an AI app runs to reach DraftCraft:
/// `draftcraft-cli mcp --connect 127.0.0.1:7979 --launch`, with the command-line tool that ships
/// next to the app (in the macOS bundle, beside the Windows exe, inside the AppImage).
pub fn server_command() -> Result<(String, Vec<String>), String> {
    let exe = std::env::current_exe().map_err(|e| format!("DraftCraft can't find its own program ({e})"))?;
    command_for(&exe, std::env::var_os("APPIMAGE").filter(|v| !v.is_empty()).map(PathBuf::from).as_deref())
}

/// [`server_command`] for the app at `exe` (inside the AppImage `appimage`, when it runs from one).
pub fn command_for(exe: &Path, appimage: Option<&Path>) -> Result<(String, Vec<String>), String> {
    let mut args: Vec<String> = vec!["mcp".into(), "--connect".into(), format!("127.0.0.1:{PORT}"), "--launch".into()];
    let program = match appimage {
        // The AppImage runs its command-line tool when its first argument is `cli`.
        Some(image) => {
            args.insert(0, "cli".into());
            image.to_path_buf()
        }
        None => {
            let dir = exe.parent().ok_or("DraftCraft's program isn't in a folder")?;
            let cli = dir.join(if cfg!(windows) { "draftcraft-cli.exe" } else { "draftcraft-cli" });
            if !cli.is_file() {
                return Err(format!("the command-line tool isn't next to DraftCraft ({})", cli.display()));
            }
            cli
        }
    };
    let program = program.to_str().ok_or("DraftCraft's folder name isn't Unicode")?.to_string();
    Ok((program, args))
}

/// The MCP settings an AI app needs, in the `mcpServers` form most apps read.
pub fn settings_json(program: &str, args: &[String]) -> Value {
    json!({ "mcpServers": { SERVER_NAME: { "command": program, "args": args } } })
}

/// The command that adds DraftCraft to Claude Code (for everything the user runs it in).
pub fn claude_code_command(program: &str, args: &[String]) -> String {
    let quote = |s: &str| {
        if !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_./:@=".contains(c)) {
            s.to_string()
        } else if cfg!(windows) {
            format!("\"{}\"", s.replace('"', "\\\""))
        } else {
            format!("'{}'", s.replace('\'', "'\\''"))
        }
    };
    let mut words = vec!["claude".to_string(), "mcp".into(), "add".into(), "--scope".into(), "user".into(), SERVER_NAME.into(), "--".into()];
    words.push(quote(program));
    words.extend(args.iter().map(|a| quote(a)));
    words.join(" ")
}

/// Add DraftCraft to `client`'s settings file `path`, keeping everything else in it. The file as
/// it was is kept beside it (`*.draftcraft-backup`); a file DraftCraft can't read is left alone.
pub fn add_to(client: Client, path: &Path, program: &str, args: &[String]) -> Result<(), String> {
    let old = match std::fs::read_to_string(path) {
        Ok(text) => Some(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(format!("can't read {} ({e})", path.display())),
    };
    let new = match client {
        Client::Codex => with_codex_server(old.as_deref().unwrap_or(""), program, args)?,
        Client::ClaudeDesktop | Client::Cursor => {
            with_json_server(old.as_deref().unwrap_or(""), program, args).map_err(|e| format!("{} {e}; it was left as it is", path.display()))?
        }
    };
    let dir = path.parent().ok_or("the settings file isn't in a folder")?;
    std::fs::create_dir_all(dir).map_err(|e| format!("can't create {} ({e})", dir.display()))?;
    if let Some(old) = &old {
        let backup = backup_path(path);
        std::fs::write(&backup, old).map_err(|e| format!("can't keep a copy of {} ({e})", path.display()))?;
    }
    // Written beside the file and renamed over it, so the app never reads half a file.
    let tmp = path.with_extension("draftcraft-tmp");
    std::fs::write(&tmp, new).map_err(|e| format!("can't write {} ({e})", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("can't write {} ({e})", path.display())
    })
}

fn backup_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    name.push(".draftcraft-backup");
    path.with_file_name(name)
}

/// `text` (a JSON settings file, maybe empty) with DraftCraft under `mcpServers`.
pub fn with_json_server(text: &str, program: &str, args: &[String]) -> Result<String, String> {
    let mut root: Value =
        if text.trim().is_empty() { json!({}) } else { serde_json::from_str(text).map_err(|e| format!("isn't valid JSON ({e})"))? };
    let obj = root.as_object_mut().ok_or("isn't a JSON object")?;
    let servers = obj.entry("mcpServers").or_insert_with(|| json!({}));
    let servers = servers.as_object_mut().ok_or("has an mcpServers that isn't an object")?;
    servers.insert(SERVER_NAME.into(), json!({ "command": program, "args": args }));
    let mut out = serde_json::to_string_pretty(&root).map_err(|e| e.to_string())?;
    out.push('\n');
    Ok(out)
}

/// `text` (Codex's `config.toml`, maybe empty) with a `[mcp_servers.draftcraft]` table for
/// DraftCraft. An earlier one is replaced in place; the rest of the file keeps its text.
pub fn with_codex_server(text: &str, program: &str, args: &[String]) -> Result<String, String> {
    // A TOML basic string takes JSON's escapes.
    let lit = |s: &str| serde_json::to_string(s).unwrap_or_default();
    let header = format!("[mcp_servers.{SERVER_NAME}]");
    let sub = format!("[mcp_servers.{SERVER_NAME}.");
    let table = format!("{header}\ncommand = {}\nargs = [{}]\n", lit(program), args.iter().map(|a| lit(a)).collect::<Vec<_>>().join(", "));
    let mut out = String::new();
    let mut placed = false;
    let mut skipping = false;
    for line in text.split_inclusive('\n') {
        let head = line.trim();
        if head.starts_with('[') {
            skipping = head == header || head.starts_with(&sub);
            if head == header && !placed {
                out.push_str(&table);
                placed = true;
            }
        }
        if !skipping {
            out.push_str(line);
        }
    }
    if !placed {
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        if !out.trim().is_empty() {
            out.push('\n');
        }
        out.push_str(&table);
    }
    toml::from_str::<toml::Table>(&out).map_err(|e| format!("Codex's config.toml can't take DraftCraft ({e}); it was left as it is"))?;
    Ok(out)
}

/// What a button in the window asked for.
enum Action {
    Add(Client),
    CopyClaudeCode,
    CopySettings,
}

/// The user's home folder.
fn home() -> Option<PathBuf> {
    let var = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(var).filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn env_path(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// Run a button's action; the outcome goes to the window's message.
fn act(app: &mut CadApp, ctx: &egui::Context, action: Action) {
    let (program, args) = match server_command() {
        Ok(c) => c,
        Err(e) => {
            app.agents.message = Some((false, e));
            return;
        }
    };
    let outcome = match action {
        Action::Add(client) => {
            let file = home().and_then(|h| client.config_file(&h, env_path("APPDATA").as_deref(), env_path("CODEX_HOME").as_deref()));
            match file.ok_or_else(|| "DraftCraft can't find your home folder".to_string()).and_then(|f| add_to(client, &f, &program, &args)) {
                Ok(()) => {
                    set_on(app, true);
                    (true, crate::tf!("Added to {app}. Restart {app} to use DraftCraft.", app = client.name()))
                }
                Err(e) => (false, crate::tf!("Couldn't add DraftCraft to {app}: {error}", app = client.name(), error = e)),
            }
        }
        Action::CopyClaudeCode => {
            ctx.copy_text(claude_code_command(&program, &args));
            set_on(app, true);
            (true, crate::tl!("Copied. Paste it in a terminal and press Return.").to_string())
        }
        Action::CopySettings => {
            ctx.copy_text(serde_json::to_string_pretty(&settings_json(&program, &args)).unwrap_or_default());
            set_on(app, true);
            (true, crate::tl!("Copied. Paste it into your AI app's MCP settings.").to_string())
        }
    };
    // Turning the connection on may have failed: that message stands.
    if app.agents.message.as_ref().is_none_or(|(ok, _)| *ok) {
        app.agents.message = Some(outcome);
    }
}

/// The Connect AI (MCP) window: the switch, and one click to add DraftCraft to an AI app.
pub fn dialog(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) {
    let t = crate::theme::Tokens::get();
    let mut action = None;
    let mut switch = None;
    egui::Window::new(crate::tl!("Connect AI (MCP)"))
        .id(egui::Id::unique("Connect AI (MCP)"))
        .open(open)
        .default_width(460.0)
        .resizable(false)
        .collapsible(false)
        .show(ctx, |ui| {
            crate::rtl::body(ui, |ui| {
                use crate::ui_kit;
                ui.set_width(470.0);
                ui.add(
                    egui::Label::new(crate::tl!("AI apps such as Claude, ChatGPT and Cursor can draw and edit in DraftCraft through MCP.")).wrap(),
                );
                ui.add_space(6.0);
                ui_kit::section(ui, "", |ui| {
                    ui.horizontal(|ui| {
                        // Opened with `--control`: on whatever the switch says, until DraftCraft quits.
                        let mut on = answering(app);
                        let flag = app.agents.from_flag;
                        if ui.add_enabled_ui(!flag, |ui| ui_kit::toggle(ui, &mut on, crate::tl!("Allow AI apps to connect"))).inner.changed() {
                            switch = Some(on);
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if answering(app) {
                                ui_kit::pill(ui, crate::tl!("On"), t.snap);
                            } else {
                                ui_kit::pill(ui, crate::tl!("Off"), t.text_faint);
                            }
                        });
                    });
                    let status = match (answering(app), app.agents.port) {
                        (true, Some(port)) => crate::tf!("On: AI apps reach DraftCraft at {address}.", address = format!("127.0.0.1:{port}")),
                        _ => crate::tl!("Off: AI apps can't reach DraftCraft.").to_string(),
                    };
                    ui_kit::hint(ui, &status);
                });
                ui_kit::section(ui, crate::tl!("Add DraftCraft to an AI app"), |ui| {
                    ui_kit::hint(
                        ui,
                        crate::tl!(
                            "One click adds DraftCraft to the app's MCP settings. Restart the app afterwards: it opens DraftCraft when it needs it."
                        ),
                    );
                    ui.add_space(2.0);
                    let width = (ui.available_width() - 2.0 * 8.0) / 3.0;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        for client in Client::ALL {
                            if app_tile(ui, client.name(), width).clicked() {
                                action = Some(Action::Add(client));
                            }
                        }
                    });
                    ui_kit::divider(ui);
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(crate::tl!("Copy Claude Code command")).clicked() {
                            action = Some(Action::CopyClaudeCode);
                        }
                        if ui.button(crate::tl!("Copy MCP settings")).clicked() {
                            action = Some(Action::CopySettings);
                        }
                    });
                });
                if let Some((ok, text)) = &app.agents.message {
                    let color = if *ok { t.snap } else { t.warn };
                    egui::Frame::new()
                        .fill(color.gamma_multiply(0.12))
                        .stroke(egui::Stroke::new(1.0, color.gamma_multiply(0.5)))
                        .corner_radius(ui_kit::RADIUS)
                        .inner_margin(egui::Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.add(egui::Label::new(egui::RichText::new(text).color(color)).wrap());
                        });
                }
            })
        });
    if let Some(on) = switch {
        set_on(app, on);
    }
    if let Some(a) = action {
        act(app, ctx, a);
    }
}

/// An AI app to add DraftCraft to: a tile with its name and "Add".
fn app_tile(ui: &mut egui::Ui, name: &str, width: f32) -> egui::Response {
    let t = crate::theme::Tokens::get();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 54.0), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let p = ui.painter();
    let fill = if resp.is_pointer_button_down_on() {
        t.accent.gamma_multiply(0.3)
    } else if resp.hovered() {
        t.control_hover
    } else {
        t.control
    };
    p.rect_filled(rect, crate::ui_kit::RADIUS, fill);
    if resp.hovered() {
        p.rect_stroke(rect, crate::ui_kit::RADIUS, egui::Stroke::new(1.0, t.accent.gamma_multiply(0.7)), egui::StrokeKind::Inside);
    }
    let clip = p.with_clip_rect(rect.shrink(4.0));
    clip.text(rect.center_top() + egui::vec2(0.0, 18.0), egui::Align2::CENTER_CENTER, name, crate::theme::body(), t.text);
    clip.text(
        rect.center_top() + egui::vec2(0.0, 37.0),
        egui::Align2::CENTER_CENTER,
        format!("+ {}", crate::tl!("Add")),
        crate::theme::small(),
        t.accent,
    );
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args() -> Vec<String> {
        vec!["mcp".into(), "--connect".into(), "127.0.0.1:7979".into(), "--launch".into()]
    }

    #[test]
    fn json_settings_keep_what_was_there() {
        let old = r#"{"theme":"dark","mcpServers":{"other":{"command":"x"}}}"#;
        let new = with_json_server(old, "/A/draftcraft-cli", &args()).unwrap();
        let v: Value = serde_json::from_str(&new).unwrap();
        assert_eq!(v["theme"], "dark");
        assert_eq!(v["mcpServers"]["other"]["command"], "x");
        assert_eq!(v["mcpServers"]["draftcraft"]["command"], "/A/draftcraft-cli");
        assert_eq!(v["mcpServers"]["draftcraft"]["args"][3], "--launch");
        // Adding again replaces DraftCraft's entry, nothing else.
        let again: Value = serde_json::from_str(&with_json_server(&new, "/B/draftcraft-cli", &args()).unwrap()).unwrap();
        assert_eq!(again["mcpServers"]["draftcraft"]["command"], "/B/draftcraft-cli");
        assert_eq!(again["mcpServers"].as_object().map(|o| o.len()), Some(2));
    }

    #[test]
    fn json_settings_from_nothing_and_refusing_a_broken_file() {
        let v: Value = serde_json::from_str(&with_json_server("", "cli", &args()).unwrap()).unwrap();
        assert_eq!(v["mcpServers"]["draftcraft"]["command"], "cli");
        assert!(with_json_server("{ not json", "cli", &args()).is_err());
        assert!(with_json_server("[1, 2]", "cli", &args()).is_err());
        assert!(with_json_server(r#"{"mcpServers": 3}"#, "cli", &args()).is_err());
    }

    #[test]
    fn codex_settings_replace_only_draftcraft() {
        let old = "model = \"o4\"\n\n[mcp_servers.draftcraft]\ncommand = \"old\"\n\n[mcp_servers.draftcraft.env]\nA = \"1\"\n\n[mcp_servers.other]\ncommand = \"x\"\n";
        let new = with_codex_server(old, "/A/draftcraft-cli", &args()).unwrap();
        let t: toml::Table = toml::from_str(&new).unwrap();
        assert_eq!(t["model"].as_str(), Some("o4"));
        let servers = t["mcp_servers"].as_table().unwrap();
        assert_eq!(servers["other"]["command"].as_str(), Some("x"));
        assert_eq!(servers["draftcraft"]["command"].as_str(), Some("/A/draftcraft-cli"));
        assert_eq!(servers["draftcraft"]["args"].as_array().map(Vec::len), Some(4));
        assert!(servers["draftcraft"].get("env").is_none(), "the old table's subtables go with it");
        assert_eq!(new.matches("[mcp_servers.draftcraft]").count(), 1);
        // From an empty file, and a path that needs escaping.
        let fresh = with_codex_server("", "C:\\Program Files\\DraftCraft\\draftcraft-cli.exe", &args()).unwrap();
        let t: toml::Table = toml::from_str(&fresh).unwrap();
        assert_eq!(t["mcp_servers"]["draftcraft"]["command"].as_str(), Some("C:\\Program Files\\DraftCraft\\draftcraft-cli.exe"));
        assert!(with_codex_server("this is = = not toml", "cli", &args()).is_err());
    }

    #[test]
    fn the_command_line_tool_is_found_beside_the_app_or_in_the_appimage() {
        let dir = std::env::temp_dir().join(format!("draftcraft-agents-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let exe = dir.join("draftcraft");
        assert!(command_for(&exe, None).is_err(), "no tool next to the app");
        let cli = dir.join(if cfg!(windows) { "draftcraft-cli.exe" } else { "draftcraft-cli" });
        std::fs::write(&cli, b"").unwrap();
        let (program, a) = command_for(&exe, None).unwrap();
        assert_eq!(Path::new(&program), cli);
        assert_eq!(a, args());
        let (program, a) = command_for(&exe, Some(Path::new("/home/u/DraftCraft.AppImage"))).unwrap();
        assert_eq!(program, "/home/u/DraftCraft.AppImage");
        assert_eq!(a[0], "cli");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn claude_code_command_quotes_what_needs_it() {
        let c = claude_code_command("/Applications/My Apps/draftcraft-cli", &args());
        assert!(c.starts_with("claude mcp add --scope user draftcraft -- "), "{c}");
        assert!(c.ends_with("mcp --connect 127.0.0.1:7979 --launch"), "{c}");
        if !cfg!(windows) {
            assert!(c.contains("'/Applications/My Apps/draftcraft-cli'"), "{c}");
        }
    }

    #[test]
    fn adding_writes_the_file_and_keeps_a_copy_of_the_old_one() {
        let dir = std::env::temp_dir().join(format!("draftcraft-agents-add-{}", std::process::id()));
        let path = dir.join("Claude").join("claude_desktop_config.json");
        add_to(Client::ClaudeDesktop, &path, "cli", &args()).unwrap();
        assert!(!backup_path(&path).exists(), "nothing to keep a copy of");
        std::fs::write(&path, r#"{"keep": 1}"#).unwrap();
        add_to(Client::ClaudeDesktop, &path, "cli", &args()).unwrap();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(v["keep"], 1);
        assert_eq!(std::fs::read_to_string(backup_path(&path)).unwrap(), r#"{"keep": 1}"#);
        // A file it can't read stays as it was.
        std::fs::write(&path, "{ broken").unwrap();
        assert!(add_to(Client::ClaudeDesktop, &path, "cli", &args()).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ broken");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn each_app_has_its_settings_file() {
        let home = Path::new("/home/u");
        let cursor = Client::Cursor.config_file(home, None, None).unwrap();
        assert!(cursor.ends_with(".cursor/mcp.json"));
        let codex = Client::Codex.config_file(home, None, None).unwrap();
        assert!(codex.ends_with(".codex/config.toml"));
        assert_eq!(Client::Codex.config_file(home, None, Some(Path::new("/c"))).unwrap(), Path::new("/c/config.toml"));
        if !cfg!(windows) {
            assert!(Client::ClaudeDesktop.config_file(home, None, None).unwrap().ends_with("claude_desktop_config.json"));
        }
    }
}
