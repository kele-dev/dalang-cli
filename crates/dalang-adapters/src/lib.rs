//! Adapters: one per CLI. An adapter does no IO. It builds the headless command for a
//! task and decodes the CLI's JSONL into [`AgentEvent`]s, so it can be tested from
//! recorded output in `fixtures/`.

pub mod claude;
pub mod codex;
pub mod env;

use dalang_core::{AgentEvent, CliId, DalangError, ErrorKind, TaskSpec};

pub use env::HostEnv;

/// Everything needed to start a worker. `env` is the complete environment: the
/// process starts from an empty one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpawnSpec {
    /// Program name, looked up on the host PATH.
    pub program: &'static str,
    /// Fixed flags only. User or model text never goes here; the prompt goes on stdin.
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub stdin: Vec<u8>,
}

pub trait Adapter: Send + Sync + std::fmt::Debug {
    fn id(&self) -> CliId;

    /// Builds the command for `spec`. Fails with `auth_missing` when the key for the
    /// chosen login mode is not in `host`, and never falls back to another mode.
    fn build(
        &self,
        spec: &TaskSpec,
        prompt: &str,
        host: &HostEnv,
    ) -> Result<SpawnSpec, DalangError>;

    /// A fresh decoder for one run (decoders keep state).
    fn decoder(&self) -> Box<dyn Decoder>;
}

pub trait Decoder: Send {
    /// Decodes one line of the CLI's stdout.
    fn feed(&mut self, line: &[u8]) -> Vec<AgentEvent>;
}

/// The adapters that exist in this version.
pub fn adapter_for(cli: CliId) -> Result<Box<dyn Adapter>, DalangError> {
    match cli {
        CliId::Claude => Ok(Box::new(claude::ClaudeAdapter)),
        CliId::Codex => Ok(Box::new(codex::CodexAdapter)),
        CliId::Agy | CliId::Opencode | CliId::Omp => Err(DalangError::new(
            ErrorKind::Usage,
            format!(
                "{} is not supported yet; v0.0 has Claude Code and Codex CLI (the other three come in v0.1)",
                cli.display_name()
            ),
        )),
    }
}

/// Parses a stdout line as a JSON object, or returns the event to record instead.
pub(crate) fn parse_line(line: &[u8]) -> Result<serde_json::Value, AgentEvent> {
    let text = String::from_utf8_lossy(line);
    let text = text.trim();
    if text.is_empty() {
        return Err(AgentEvent::Other {
            raw_type: "blank".into(),
        });
    }
    match serde_json::from_str::<serde_json::Value>(text) {
        Ok(v) if v.is_object() => Ok(v),
        _ => Err(AgentEvent::Other {
            raw_type: "non_json".into(),
        }),
    }
}

pub(crate) fn str_field(v: &serde_json::Value, key: &str) -> Option<String> {
    v.get(key).and_then(|x| x.as_str()).map(str::to_string)
}

pub(crate) fn u64_field(v: &serde_json::Value, key: &str) -> Option<u64> {
    v.get(key).and_then(serde_json::Value::as_u64)
}

/// Shortens a detail string (a shell command, a query) for an event.
pub(crate) fn short(s: &str) -> String {
    const MAX: usize = 200;
    let s = s.trim();
    if s.chars().count() <= MAX {
        s.to_string()
    } else {
        let cut: String = s.chars().take(MAX).collect();
        format!("{cut}...")
    }
}
