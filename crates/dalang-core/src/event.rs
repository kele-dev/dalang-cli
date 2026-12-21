//! Normalized worker events. Every adapter turns its CLI's JSONL into these.

use serde::{Deserialize, Serialize};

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
    },
    ToolResult {
        ok: bool,
    },
    FileChange {
        path: String,
        change: FileChangeKind,
    },
    /// A usage report. `cumulative` is true when it replaces earlier reports
    /// (Claude Code's `result` carries the run total) instead of adding to them.
    Usage {
        usage: Usage,
        cumulative: bool,
    },
    Final {
        text: String,
        is_error: bool,
    },
    Error {
        message: String,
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
}
