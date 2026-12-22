//! Claude Code adapter.
//!
//! A Claude Code worker always runs with `--bare` and `ANTHROPIC_API_KEY` (ToS policy):
//! in bare mode Claude Code does not use the claude.ai login, the Console login or
//! `CLAUDE_CODE_OAUTH_TOKEN`, and it skips the project's hooks and MCP servers.
//! Read-only tasks run in `dontAsk` mode, which denies every call that would need approval.

use sasori_core::event::CostSource;
use sasori_core::{AgentEvent, AuthMode, CliId, ErrorKind, SasoriError, TaskSpec, Usage};
use serde_json::Value;

use crate::env::build_env;
use crate::{Adapter, BuildCtx, Decoder, SpawnSpec, parse_line, short, str_field, u64_field};

pub const API_KEY_VAR: &str = "ANTHROPIC_API_KEY";

/// Variables Claude Code may need besides the base allowlist.
const EXTRA_ALLOW: &[&str] = &["CLAUDE_CONFIG_DIR"];

#[derive(Debug, Clone, Copy, Default)]
pub struct ClaudeAdapter;

impl Adapter for ClaudeAdapter {
    fn id(&self) -> CliId {
        CliId::Claude
    }

    fn program(&self) -> &'static str {
        "claude"
    }

    fn api_key_vars(&self) -> &'static [&'static str] {
        &[API_KEY_VAR]
    }

    fn build(
        &self,
        spec: &TaskSpec,
        prompt: &str,
        ctx: &BuildCtx<'_>,
    ) -> Result<SpawnSpec, SasoriError> {
        let host = ctx.host;
        if spec.auth != AuthMode::ApiKey {
            return Err(SasoriError::new(
                ErrorKind::TosDenied,
                "Claude Code: a worker started by Sasori only runs with an API key",
            ));
        }
        if !spec.kind.is_read_only() {
            return Err(SasoriError::new(
                ErrorKind::Usage,
                format!(
                    "task kind {} is not supported in v0.0 (read-only only)",
                    spec.kind
                ),
            ));
        }
        let key = host.non_empty(API_KEY_VAR).ok_or_else(|| {
            SasoriError::new(
                ErrorKind::AuthMissing,
                format!(
                    "Claude Code worker needs {API_KEY_VAR} (an Anthropic Console key); \
                     Sasori never uses your claude.ai login"
                ),
            )
        })?;

        let mut args: Vec<String> = [
            "--bare",
            "-p",
            "--output-format",
            "stream-json",
            "--verbose",
            "--permission-mode",
            "dontAsk",
            "--permission-prompts",
            "none",
            "--disallowedTools",
            "Edit,Write,NotebookEdit",
        ]
        .into_iter()
        .map(String::from)
        .collect();
        if let Some(model) = &spec.model {
            args.push("--model".into());
            args.push(model.clone());
        }

        Ok(SpawnSpec {
            program: self.program(),
            args,
            env: build_env(host, EXTRA_ALLOW, vec![(API_KEY_VAR.into(), key.into())]),
            stdin: prompt.as_bytes().to_vec(),
            keep_stdin_open: false,
            create_dirs: vec![],
        })
    }

    fn decoder(&self) -> Box<dyn Decoder> {
        Box::new(ClaudeDecoder)
    }
}

/// Decodes `--output-format stream-json --verbose`.
#[derive(Debug, Default)]
pub struct ClaudeDecoder;

impl Decoder for ClaudeDecoder {
    fn feed(&mut self, line: &[u8]) -> Vec<AgentEvent> {
        let v = match parse_line(line) {
            Ok(v) => v,
            Err(e) => return vec![e],
        };
        let ty = str_field(&v, "type").unwrap_or_default();
        match ty.as_str() {
            "system" => {
                let sub = str_field(&v, "subtype").unwrap_or_default();
                if sub == "init" {
                    vec![AgentEvent::Started {
                        session_id: str_field(&v, "session_id"),
                        model: str_field(&v, "model"),
                    }]
                } else {
                    vec![AgentEvent::Other {
                        raw_type: format!("system/{sub}"),
                    }]
                }
            }
            "assistant" => content_blocks(&v)
                .filter_map(|b| match str_field(b, "type").as_deref() {
                    Some("text") => str_field(b, "text").map(|text| AgentEvent::Message { text }),
                    Some("thinking") => {
                        str_field(b, "thinking").map(|text| AgentEvent::Reasoning { text })
                    }
                    Some("tool_use") => Some(AgentEvent::ToolCall {
                        name: str_field(b, "name").unwrap_or_else(|| "unknown".into()),
                        detail: tool_detail(b.get("input")),
                    }),
                    _ => None,
                })
                .collect(),
            "user" => content_blocks(&v)
                .filter(|b| str_field(b, "type").as_deref() == Some("tool_result"))
                .map(|b| AgentEvent::ToolResult {
                    ok: !b.get("is_error").and_then(Value::as_bool).unwrap_or(false),
                })
                .collect(),
            "result" => decode_result(&v),
            other => vec![AgentEvent::Other {
                raw_type: if other.is_empty() {
                    "unknown".into()
                } else {
                    other.into()
                },
            }],
        }
    }
}

fn content_blocks(v: &Value) -> impl Iterator<Item = &Value> {
    v.get("message")
        .and_then(|m| m.get("content"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

fn tool_detail(input: Option<&Value>) -> Option<String> {
    let input = input?;
    ["command", "file_path", "pattern", "path", "url", "query"]
        .iter()
        .find_map(|k| input.get(*k).and_then(Value::as_str))
        .map(short)
}

fn decode_result(v: &Value) -> Vec<AgentEvent> {
    let subtype = str_field(v, "subtype").unwrap_or_default();
    let is_error =
        v.get("is_error").and_then(Value::as_bool).unwrap_or(false) || subtype != "success";
    let mut out = Vec::new();

    let u = v.get("usage");
    let cost = v.get("total_cost_usd").and_then(Value::as_f64);
    let usage = Usage {
        input_tokens: u.and_then(|u| u64_field(u, "input_tokens")),
        output_tokens: u.and_then(|u| u64_field(u, "output_tokens")),
        cache_read_tokens: u.and_then(|u| u64_field(u, "cache_read_input_tokens")),
        cache_write_tokens: u.and_then(|u| u64_field(u, "cache_creation_input_tokens")),
        reasoning_tokens: None,
        cost_usd: cost,
        cost_source: if cost.is_some() {
            CostSource::Reported
        } else {
            CostSource::Unknown
        },
    };
    out.push(AgentEvent::Usage {
        usage,
        cumulative: true,
    });

    let text = str_field(v, "result").unwrap_or_else(|| {
        if is_error {
            format!("Claude Code ended with {subtype}")
        } else {
            String::new()
        }
    });
    if is_error {
        out.push(AgentEvent::Error {
            message: short(&text),
        });
    }
    out.push(AgentEvent::Final { text, is_error });
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::HostEnv;
    use sasori_core::TaskKind;

    fn spec() -> TaskSpec {
        sasori_core::spec::test_spec(CliId::Claude, TaskKind::Explore)
    }

    #[test]
    fn needs_an_api_key_and_never_falls_back() {
        let err = ClaudeAdapter
            .build(
                &spec(),
                "p",
                &BuildCtx::new(
                    &HostEnv::from_pairs([("CLAUDE_CODE_OAUTH_TOKEN", "x")]),
                    std::path::Path::new("."),
                ),
            )
            .unwrap_err();
        assert_eq!(err.kind, ErrorKind::AuthMissing);
    }

    #[test]
    fn builds_bare_read_only_command() {
        let host = HostEnv::from_pairs([
            ("ANTHROPIC_API_KEY", "sk-ant-test"),
            ("CLAUDE_CODE_OAUTH_TOKEN", "oauth"),
            ("OPENAI_API_KEY", "sk-openai"),
            ("PATH", "/bin"),
        ]);
        let mut s = spec();
        s.model = Some("sonnet".into());
        let sp = ClaudeAdapter
            .build(
                &s,
                "the prompt",
                &BuildCtx::new(&host, std::path::Path::new(".")),
            )
            .expect("build");
        assert_eq!(sp.program, "claude");
        assert_eq!(&sp.args[..2], ["--bare", "-p"]);
        assert!(
            sp.args
                .windows(2)
                .any(|w| w == ["--permission-mode", "dontAsk"])
        );
        assert!(sp.args.windows(2).any(|w| w == ["--model", "sonnet"]));
        assert!(!sp.args.iter().any(|a| a.contains("the prompt")));
        assert_eq!(sp.stdin, b"the prompt");
        let names: Vec<&str> = sp.env.iter().map(|(k, _)| k.as_str()).collect();
        assert!(names.contains(&"ANTHROPIC_API_KEY"));
        assert!(!names.contains(&"CLAUDE_CODE_OAUTH_TOKEN"));
        assert!(!names.contains(&"OPENAI_API_KEY"));
    }

    #[test]
    fn refuses_subscription_and_write_kinds() {
        let host = HostEnv::from_pairs([("ANTHROPIC_API_KEY", "k")]);
        let mut s = spec();
        s.auth = AuthMode::Subscription;
        assert_eq!(
            ClaudeAdapter
                .build(&s, "p", &BuildCtx::new(&host, std::path::Path::new(".")))
                .unwrap_err()
                .kind,
            ErrorKind::TosDenied
        );
        let s = sasori_core::spec::test_spec(CliId::Claude, TaskKind::Edit);
        assert_eq!(
            ClaudeAdapter
                .build(&s, "p", &BuildCtx::new(&host, std::path::Path::new(".")))
                .unwrap_err()
                .kind,
            ErrorKind::Usage
        );
    }

    #[test]
    fn decodes_error_result() {
        let mut d = ClaudeDecoder;
        let ev = d.feed(br#"{"type":"result","subtype":"success","is_error":true,"result":"Invalid API key","total_cost_usd":0}"#);
        assert!(matches!(
            ev.last(),
            Some(AgentEvent::Final { is_error: true, .. })
        ));
        assert!(ev.iter().any(|e| matches!(e, AgentEvent::Error { .. })));
    }

    #[test]
    fn non_json_is_recorded_not_fatal() {
        let mut d = ClaudeDecoder;
        assert_eq!(
            d.feed(b"Waiting for background work to finish"),
            vec![AgentEvent::Other {
                raw_type: "non_json".into()
            }]
        );
    }
}
