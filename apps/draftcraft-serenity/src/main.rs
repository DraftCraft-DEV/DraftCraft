//! draftcraft-serenity — DraftCraft's SerenityOS frontend.
//!
//!   draftcraft-serenity [<drawing.dxf|.dwg|.json>] [--sample] [--size WxH] [--shot out.ppm]
//!                       [--tab NAME] [--cmd "LINE 0,0 10,10"] [--timing]
//!
//! On SerenityOS it opens one LibGUI window: the Windows-style ribbon on top (the same `TABS` the desktop app
//! draws), the drawing rasterised by `draftcraft-render` underneath, a command line and the drafting toggles. Drag
//! pans, the wheel zooms, `F` fits, `Tab` cycles the ribbon, Enter runs what is typed.
//!
//! On any other host there is no LibGUI, so `--shot` renders the *same* frames the window would show to a PPM file —
//! which is how the pixels are checked in CI without a SerenityOS machine.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

mod app;
mod host;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut width: usize = 1200;
    let mut height: usize = 800;
    let mut shot: Option<String> = None;
    let mut file: Option<String> = None;
    let mut sample = false;
    let mut tab: Option<String> = None;
    let mut commands: Vec<String> = Vec::new();
    let mut timing = false;
    let mut layers = false;

    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        match a {
            "--sample" => sample = true,
            "--shot" => {
                i += 1;
                shot = args.get(i).cloned();
            }
            "--size" => {
                i += 1;
                if let Some(s) = args.get(i)
                    && let Some((w, h)) = s.split_once('x')
                    && let (Ok(w), Ok(h)) = (w.parse::<usize>(), h.parse::<usize>())
                    && w >= 320
                    && h >= 240
                {
                    width = w;
                    height = h;
                }
            }
            "--tab" => {
                i += 1;
                tab = args.get(i).cloned();
            }
            "--cmd" => {
                i += 1;
                if let Some(c) = args.get(i) {
                    commands.push(c.clone());
                }
            }
            "--timing" => timing = true,
            "--layers" => layers = true,
            other if other.starts_with("--") => {
                eprintln!("draftcraft-serenity: unknown option {other}");
                return ExitCode::from(2);
            }
            other => file = Some(other.to_string()),
        }
        i += 1;
    }

    match host::run(file.as_deref(), sample, width, height, shot.as_deref(), tab.as_deref(), &commands, timing, layers) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("draftcraft-serenity: {e}");
            ExitCode::FAILURE
        }
    }
}
