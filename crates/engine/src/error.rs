#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("{}", unknown_command_msg(.0))]
    UnknownCommand(String),
    #[error("command `{0}` is not available right now: {1}")]
    Disabled(String, String),
    #[error("invalid parameters for `{cmd}`: {msg}")]
    BadParams { cmd: String, msg: String },
    #[error("no active document")]
    NoDocument,
    #[error("{0}")]
    Other(String),
    /// A command panicked; the guard kept the drawing as it was (a bug: please report it).
    #[error("internal error in `{0}` (the drawing was kept as it was): {1}")]
    Internal(String, String),
}

impl From<draftcraft_doc::DocError> for EngineError {
    fn from(e: draftcraft_doc::DocError) -> Self {
        EngineError::Other(e.to_string())
    }
}

pub type Result<T> = std::result::Result<T, EngineError>;

fn unknown_command_msg(name: &str) -> String {
    let t = name.trim();
    if !t.is_empty() && t.parse::<f64>().is_ok() {
        format!("unknown command `{t}`. A number is not a command; type a command name or a system variable.")
    } else {
        format!("unknown command `{t}`")
    }
}
