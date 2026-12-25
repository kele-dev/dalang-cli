//! Normalized worker events. Every adapter turns its CLI's JSONL into these.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

use crate::spec::{AuthMode, CliId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileChangeKind {
    Add,
    Update,
    Delete,
}

/// Token counts and cost for one run. `None` means the CLI did not report it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Usage {
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub cache_read_tokens: Option<u64>,
    pub cache_write_tokens: Option<u64>,
    pub reasoning_tokens: Option<u64>,
    pub cost_usd: Option<f64>,
    pub cost_source: CostSource,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CostSource {
    /// The CLI reported the cost itself.
    Reported,
    /// Computed from the price catalog (v0.3).
    Catalog,
    #[default]
    Unknown,
}

impl Usage {
    /// Adds another report to this one. Counts that are `None` on both sides stay `None`.
    pub fn add(&mut self, other: &Usage) {
        fn sum(a: Option<u64>, b: Option<u64>) -> Option<u64> {
            match (a, b) {
                (None, None) => None,
                (a, b) => Some(a.unwrap_or(0) + b.unwrap_or(0)),
            }
        }
        self.input_tokens = sum(self.input_tokens, other.input_tokens);
        self.output_tokens = sum(self.output_tokens, other.output_tokens);
        self.cache_read_tokens = sum(self.cache_read_tokens, other.cache_read_tokens);
        self.cache_write_tokens = sum(self.cache_write_tokens, other.cache_write_tokens);
        self.reasoning_tokens = sum(self.reasoning_tokens, other.reasoning_tokens);
        if other.cost_usd.is_some() {
            self.cost_usd = Some(self.cost_usd.unwrap_or(0.0) + other.cost_usd.unwrap_or(0.0));
            self.cost_source = other.cost_source;
        }
    }
}

/// What one model used in a run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelUsage {
    /// The model's name as the CLI reports it.
    pub model: String,
    pub usage: Usage,
}

/// The most lines of a tool's output an event carries.
const OUTPUT_LINES: usize = 40;
/// The most characters of a tool's output an event carries.
const OUTPUT_CHARS: usize = 4_000;

/// The end of what a tool printed. It goes to the window only and is not stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolOutput {
    /// The last lines, without escape sequences and control characters.
    pub text: String,
    /// How many lines there were before the cut.
    pub lines: u32,
}

impl ToolOutput {
    /// Cleans and cuts raw output. `None` when nothing but blank text is left.
    ///
    /// The output can be several MB, so it is read once and only the lines that may be
    /// kept are held in memory.
    pub fn from_raw(raw: &str) -> Option<Self> {
        let mut kept: VecDeque<String> = VecDeque::with_capacity(OUTPUT_LINES);
        let mut line = String::new();
        let mut lines = 0u32;
        let mut returned = false;
        let mut blank = true;
        plain_chars(raw, |c| match c {
            '\n' => {
                push_line(&mut kept, &mut line);
                lines = lines.saturating_add(1);
                returned = false;
            }
            '\r' => returned = true,
            c => {
                // The line is dropped only when something overwrites it, so `\r\n` is a
                // line break and a last progress report stays visible.
                if std::mem::take(&mut returned) {
                    line.clear();
                }
                blank &= c.is_whitespace();
                line.push(c);
                // A very long line is trimmed now and then, not on every character.
                if line.len() > OUTPUT_CHARS * 8 {
                    keep_end(&mut line, OUTPUT_CHARS);
                }
            }
        });
        if !line.is_empty() {
            push_line(&mut kept, &mut line);
            lines = lines.saturating_add(1);
        }
        if blank {
            return None;
        }
        let mut text = Vec::from(kept).join("\n");
        keep_end(&mut text, OUTPUT_CHARS);
        Some(Self { text, lines })
    }
}

/// Moves `line` into the ring of last lines and leaves it empty.
fn push_line(kept: &mut VecDeque<String>, line: &mut String) {
    let mut spare = if kept.len() == OUTPUT_LINES {
        kept.pop_front().unwrap_or_default()
    } else {
        String::new()
    };
    spare.clear();
    keep_end(line, OUTPUT_CHARS);
    kept.push_back(std::mem::replace(line, spare));
}

/// Keeps the last `max` characters.
fn keep_end(s: &mut String, max: usize) {
    if let Some((at, _)) = s.char_indices().rev().nth(max.saturating_sub(1)) {
        s.drain(..at);
    }
}

/// Where [`plain_chars`] is inside a terminal escape sequence.
#[derive(Debug, Clone, Copy)]
enum Escape {
    None,
    /// After `ESC`.
    Start,
    /// A sequence such as `ESC ( B`.
    Intermediate,
    /// `ESC [`.
    Csi,
    /// `ESC ]`.
    Osc,
    /// An `ESC` inside `ESC ]`, which `\` turns into its end.
    OscEnd,
}

fn escape_step(state: Escape, c: char) -> (Escape, Option<char>) {
    match (state, c) {
        (Escape::None, '\u{1b}') => (Escape::Start, None),
        (Escape::None, '\t' | '\n' | '\r') => (Escape::None, Some(c)),
        (Escape::None, c) => (Escape::None, (!c.is_control()).then_some(c)),
        (Escape::Start, '[') => (Escape::Csi, None),
        (Escape::Start, ']') => (Escape::Osc, None),
        (Escape::Start | Escape::Intermediate, ' '..='/') => (Escape::Intermediate, None),
        (Escape::Start | Escape::Intermediate, '0'..='~') => (Escape::None, None),
        (Escape::Csi, ' '..='?') => (Escape::Csi, None),
        (Escape::Csi, '@'..='~') => (Escape::None, None),
        (Escape::Osc, '\u{7}') | (Escape::OscEnd, '\\') => (Escape::None, None),
        (Escape::Osc, '\u{1b}') => (Escape::OscEnd, None),
        (Escape::Osc, _) => (Escape::Osc, None),
        (Escape::OscEnd, c) => escape_step(Escape::Start, c),
        // Not part of a sequence after all.
        (Escape::Start | Escape::Intermediate | Escape::Csi, c) => escape_step(Escape::None, c),
    }
}

/// Passes on the characters of `text` that are safe to show: terminal escape sequences and
/// control characters are left out, except tab, line feed and carriage return.
pub fn plain_chars(text: &str, mut sink: impl FnMut(char)) {
    let mut state = Escape::None;
    for c in text.chars() {
        let (next, out) = escape_step(state, c);
        state = next;
        if let Some(c) = out {
            sink(c);
        }
    }
}

/// What a worker asks permission for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalKind {
    /// Run a command outside what the sandbox allows (or with network access).
    Command,
    /// Write files outside what the sandbox allows.
    FileChange,
}

/// The answer to an approval request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalDecision {
    /// Allow this once.
    Accept,
    /// Allow this and the same kind of request for the rest of the task.
    AcceptForSession,
    /// Refuse; the worker carries on without it.
    Decline,
}

/// An answer for one pending approval of a running task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovalAnswer {
    pub approval_id: String,
    pub decision: ApprovalDecision,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AgentEvent {
    Started {
        session_id: Option<String>,
        model: Option<String>,
    },
    Message {
        text: String,
    },
    Reasoning {
        text: String,
    },
    ToolCall {
        name: String,
        detail: Option<String>,
        /// The CLI's id of the call. Tools can run side by side, so this pairs a result
        /// with its call.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        call_id: Option<String>,
        /// The changed lines of an edit, each with `-` or `+`, bounded.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        diff: Option<String>,
    },
    ToolResult {
        ok: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        call_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        output: Option<ToolOutput>,
    },
    FileChange {
        path: String,
        change: FileChangeKind,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        diff: Option<String>,
    },
    /// A usage report. `cumulative` is true when it replaces earlier reports
    /// (Claude Code's `result` carries the run total) instead of adding to them.
    Usage {
        usage: Usage,
        cumulative: bool,
    },
    /// The run's usage per model, for CLIs that report it. Replaces earlier reports.
    ModelUsage {
        models: Vec<ModelUsage>,
    },
    Final {
        text: String,
        is_error: bool,
    },
    Error {
        message: String,
    },
    /// The CLI itself stopped because it reached the budget it was given.
    BudgetReached,
    /// The worker waits for the user's permission (only when someone can answer: tasks
    /// from the app on a session protocol).
    ApprovalRequest {
        approval_id: String,
        kind: ApprovalKind,
        command: Option<String>,
        cwd: Option<String>,
        reason: Option<String>,
    },
    /// The request was answered (or withdrawn when `decision` is `None`).
    ApprovalResolved {
        approval_id: String,
        decision: Option<ApprovalDecision>,
    },
    /// A message the user added to the running task (steering). `accepted` is false when
    /// the worker refused it (for example because the turn had just ended).
    Steered {
        text: String,
        accepted: bool,
        message: Option<String>,
    },
    /// Mandor starts another run of the task, on the worker named here. It comes from
    /// Mandor, not from a worker.
    NextRun {
        number: u32,
        /// Id in the catalog.
        worker: String,
        cli: CliId,
        model: Option<String>,
        auth: AuthMode,
        /// The last run's error message, on one line.
        reason: String,
    },
    Other {
        raw_type: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_serialize_with_a_type_tag() {
        let e = AgentEvent::Final {
            text: "hi".into(),
            is_error: false,
        };
        let json = serde_json::to_string(&e).expect("serialize");
        assert_eq!(json, r#"{"type":"final","text":"hi","is_error":false}"#);
    }

    #[test]
    fn usage_adds_and_keeps_unknowns() {
        let mut a = Usage {
            input_tokens: Some(10),
            ..Usage::default()
        };
        a.add(&Usage {
            input_tokens: Some(5),
            output_tokens: Some(2),
            ..Usage::default()
        });
        assert_eq!(a.input_tokens, Some(15));
        assert_eq!(a.output_tokens, Some(2));
        assert_eq!(a.reasoning_tokens, None);
        assert_eq!(a.cost_source, CostSource::Unknown);
    }

    fn output(raw: &str) -> ToolOutput {
        ToolOutput::from_raw(raw).expect("output")
    }

    #[test]
    fn output_loses_escape_sequences_and_control_characters() {
        let o = output(
            "\u{1b}[1;32mok\u{1b}[0m\t1\u{7}\u{8}\u{9b}\n\u{1b}]0;title\u{7}a\u{1b}]8;;x\u{1b}\\b\u{1b}(Bc\u{1b}=d\u{1b}[3",
        );
        assert_eq!(o.text, "ok\t1\nabcd");
        assert_eq!(o.lines, 2);
    }

    #[test]
    fn output_keeps_what_follows_the_last_carriage_return() {
        let o = output("10%\r55%\r100%\r\ndone\r\n");
        assert_eq!(o.text, "100%\ndone");
        assert_eq!(o.lines, 2);
        assert_eq!(output("1%\r2%\r").text, "2%");
    }

    #[test]
    fn output_keeps_the_end_within_the_limits() {
        let many: String = (1..=100).map(|n| format!("{n}\n")).collect();
        let o = output(&many);
        assert_eq!(o.lines, 100);
        assert_eq!(o.text.lines().count(), 40);
        assert!(o.text.starts_with("61\n") && o.text.ends_with("\n100"));

        let long = format!("start{}end", "\u{e9}".repeat(50_000));
        let o = output(&long);
        assert_eq!(o.lines, 1);
        assert_eq!(o.text.chars().count(), 4_000);
        assert!(o.text.ends_with("\u{e9}end"));
    }

    #[test]
    fn blank_output_is_none() {
        for raw in ["", "\n\n", "  \t\r\n", "\u{1b}[2J\u{1b}[H\n"] {
            assert_eq!(ToolOutput::from_raw(raw), None, "{raw:?}");
        }
    }

    #[test]
    fn empty_tool_fields_are_left_out() {
        let e = AgentEvent::ToolResult {
            ok: true,
            call_id: None,
            output: None,
        };
        let json = serde_json::to_string(&e).expect("serialize");
        assert_eq!(json, r#"{"type":"tool_result","ok":true}"#);
        assert_eq!(serde_json::from_str::<AgentEvent>(&json).ok(), Some(e));
    }

    #[test]
    fn model_usage_serializes_with_its_tag() {
        let e = AgentEvent::ModelUsage {
            models: vec![ModelUsage {
                model: "m".into(),
                usage: Usage::default(),
            }],
        };
        let json = serde_json::to_string(&e).expect("serialize");
        assert!(json.starts_with(r#"{"type":"model_usage","models":[{"model":"m""#));
    }
}
