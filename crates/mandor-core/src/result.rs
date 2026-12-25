//! The worker result (`result.json`).

use serde::{Deserialize, Serialize};

use crate::error::{ErrorKind, MandorError};
use crate::event::{ModelUsage, Usage};
use crate::router::Route;
use crate::spec::{AuthMode, CliId};
use crate::write::WriteOutcome;

pub const RESULT_SCHEMA: &str = "mandor.result/v0";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    Ok,
    Failed,
    Timeout,
    Cancelled,
    Denied,
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SummarySource {
    /// Taken from the worker's `<mandor-result>` block.
    Block,
    /// The first words of the final answer, because the block was missing.
    Truncated,
    /// No final answer at all.
    None,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorInfo {
    pub kind: ErrorKind,
    pub message: String,
}

impl From<&MandorError> for ErrorInfo {
    fn from(e: &MandorError) -> Self {
        Self {
            kind: e.kind,
            message: e.message.clone(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExitInfo {
    pub code: Option<i32>,
    /// Unix signal number, when the process was killed by one.
    pub signal: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkerResult {
    pub schema: String,
    pub task_id: String,
    pub cli: CliId,
    pub model: Option<String>,
    pub auth_mode: AuthMode,
    pub status: RunStatus,
    pub error: Option<ErrorInfo>,
    pub summary: String,
    pub summary_source: SummarySource,
    pub final_text: Option<String>,
    pub session_id: Option<String>,
    pub files_changed: Vec<String>,
    /// Things the caller should know that did not make the run fail, for example
    /// files that changed during a read-only task.
    #[serde(default)]
    pub warnings: Vec<String>,
    pub usage: Usage,
    /// The same usage split by model, for CLIs that report it. Empty when they do not.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub usage_by_model: Vec<ModelUsage>,
    pub exit: Option<ExitInfo>,
    pub started_at: String,
    pub finished_at: String,
    pub duration_ms: u64,
    /// For tasks that write: their changes and where those stand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub write: Option<WriteOutcome>,
    /// Why `auto` took this worker; `None` when the caller named it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route: Option<Route>,
}

impl WorkerResult {
    /// Exit code of `mandor run` for this result.
    pub fn exit_code(&self) -> i32 {
        match &self.error {
            Some(e) => e.kind.exit_code(),
            None => crate::error::EXIT_OK,
        }
    }
}
