//! Decoder tests from recorded CLI output in `fixtures/`.

use std::path::PathBuf;

use mandor_adapters::agy::AgyDecoder;
use mandor_adapters::omp::OmpDecoder;
use mandor_adapters::opencode::OpencodeDecoder;
use mandor_adapters::{Decoder, claude::ClaudeDecoder, codex::CodexDecoder};
use mandor_core::event::CostSource;
use mandor_core::{AgentEvent, Decoded, ErrorKind, ExitInfo, StopReason, SummarySource, classify};

fn fixture(path: &str) -> Vec<u8> {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(path);
    std::fs::read(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()))
}

fn decode(mut decoder: impl Decoder, bytes: &[u8]) -> (Vec<AgentEvent>, Decoded) {
    let mut events = Vec::new();
    let mut decoded = Decoded::default();
    for line in bytes.split(|b| *b == b'\n').filter(|l| !l.is_empty()) {
        for e in decoder.feed(line) {
            decoded.apply(&e);
            events.push(e);
        }
    }
    (events, decoded)
}

const EXIT_0: ExitInfo = ExitInfo {
    code: Some(0),
    signal: None,
};

#[test]
fn claude_read_only_ok() {
    let (events, d) = decode(ClaudeDecoder, &fixture("claude/read_only_ok.jsonl"));
    assert_eq!(
        d.session_id.as_deref(),
        Some("5d3c1a0e-7f1b-4f5e-9a51-0c4f0a6b2d11")
    );
    assert_eq!(d.model.as_deref(), Some("claude-sonnet-4-5"));
    assert!(events.iter().any(|e| matches!(
        e,
        AgentEvent::ToolCall { name, detail: Some(p) } if name == "Read" && p == "/repo/src/auth.rs"
    )));
    assert!(events.contains(&AgentEvent::ToolResult { ok: true }));
    assert_eq!(d.usage.input_tokens, Some(1200));
    assert_eq!(d.usage.cache_read_tokens, Some(9000));
    assert_eq!(d.usage.cache_write_tokens, Some(300));
    assert_eq!(d.usage.output_tokens, Some(210));
    assert_eq!(d.usage.cost_usd, Some(0.0123));
    assert_eq!(d.usage.cost_source, CostSource::Reported);

    let c = classify(&d, EXIT_0, StopReason::Exited);
    assert_eq!(c.error, None);
    assert_eq!(c.summary, "src/auth.rs exposes login() and nothing else.");
    assert_eq!(c.summary_source, SummarySource::Block);
}

#[test]
fn claude_model_usage_ok() {
    let (events, d) = decode(ClaudeDecoder, &fixture("claude/model_usage_ok.jsonl"));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, AgentEvent::ModelUsage { .. }))
    );
    // The run's total is the sum of its models, subagent included.
    assert_eq!(d.usage.input_tokens, Some(3700));
    assert_eq!(d.usage.output_tokens, Some(310));
    assert_eq!(d.usage.cache_read_tokens, Some(9000));
    assert_eq!(d.usage.cache_write_tokens, Some(300));
    assert!((d.usage.cost_usd.unwrap_or(0.0) - 0.0153).abs() < 1e-9);
    assert_eq!(d.usage.cost_source, CostSource::Reported);

    assert_eq!(d.usage_by_model.len(), 2);
    let haiku = &d.usage_by_model[0];
    assert_eq!(haiku.model, "claude-haiku-4-5");
    assert_eq!(haiku.usage.input_tokens, Some(2500));
    assert_eq!(haiku.usage.output_tokens, Some(100));
    assert_eq!(haiku.usage.cache_read_tokens, Some(0));
    assert_eq!(haiku.usage.cache_write_tokens, Some(0));
    assert!((haiku.usage.cost_usd.unwrap_or(0.0) - 0.0030).abs() < 1e-9);
    let sonnet = &d.usage_by_model[1];
    assert_eq!(sonnet.model, "claude-sonnet-4-5");
    assert_eq!(sonnet.usage.input_tokens, Some(1200));
    assert_eq!(sonnet.usage.output_tokens, Some(210));
    assert_eq!(sonnet.usage.cache_read_tokens, Some(9000));
    assert_eq!(sonnet.usage.cache_write_tokens, Some(300));
    assert!((sonnet.usage.cost_usd.unwrap_or(0.0) - 0.0123).abs() < 1e-9);
}

#[test]
fn claude_without_model_usage_has_no_per_model_rows() {
    for f in ["claude/read_only_ok.jsonl", "claude/real_invalid_key.jsonl"] {
        let (events, d) = decode(ClaudeDecoder, &fixture(f));
        assert!(d.usage_by_model.is_empty(), "{f}");
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, AgentEvent::ModelUsage { .. })),
            "{f}"
        );
    }
}

#[test]
fn claude_auth_error_is_worker_error() {
    let (_, d) = decode(ClaudeDecoder, &fixture("claude/auth_error.jsonl"));
    assert!(d.final_is_error);
    let c = classify(&d, EXIT_0, StopReason::Exited);
    let e = c.error.expect("error");
    assert_eq!(e.kind, ErrorKind::WorkerError);
    assert_eq!(e.message, "Invalid API key");
}

#[test]
fn claude_real_invalid_key_recording() {
    // Real output of Claude Code 2.1.353 with a bad key: exit code 1, is_error result.
    let (events, d) = decode(ClaudeDecoder, &fixture("claude/real_invalid_key.jsonl"));
    assert!(matches!(events.first(), Some(AgentEvent::Started { .. })));
    assert!(d.final_is_error);
    assert_eq!(
        d.final_text.as_deref(),
        Some("Invalid API key \u{b7} Fix external API key")
    );
    assert_eq!(d.usage.cost_usd, Some(0.0));
    let c = classify(
        &d,
        ExitInfo {
            code: Some(1),
            signal: None,
        },
        StopReason::Exited,
    );
    let e = c.error.expect("error");
    assert_eq!(e.kind, ErrorKind::WorkerExit);
    assert!(e.message.contains("Invalid API key"));
}

#[test]
fn codex_read_only_ok() {
    let (events, d) = decode(
        CodexDecoder::default(),
        &fixture("codex/read_only_ok.jsonl"),
    );
    assert_eq!(
        d.session_id.as_deref(),
        Some("0199a213-81c0-7800-8aa1-bbab2a035a53")
    );
    assert!(events.iter().any(|e| matches!(
        e,
        AgentEvent::ToolCall { name, detail: Some(c) } if name == "shell" && c.contains("rg -n login")
    )));
    assert!(events.contains(&AgentEvent::ToolResult { ok: true }));
    assert_eq!(d.usage.input_tokens, Some(18200));
    assert_eq!(d.usage.cache_read_tokens, Some(12000));
    assert_eq!(d.usage.output_tokens, Some(640));
    assert_eq!(d.usage.reasoning_tokens, Some(210));
    assert_eq!(d.usage.cost_usd, None);
    assert_eq!(d.usage.cost_source, CostSource::Unknown);

    let c = classify(&d, EXIT_0, StopReason::Exited);
    assert_eq!(c.error, None);
    assert_eq!(
        c.summary,
        "The auth module is one function, login(), in src/auth.rs."
    );
}

#[test]
fn codex_turn_failed_reports_the_last_error() {
    let (_, d) = decode(CodexDecoder::default(), &fixture("codex/turn_failed.jsonl"));
    assert_eq!(d.final_text, None);
    // Codex exits non-zero after turn.failed; the message carries the reason.
    let c = classify(
        &d,
        ExitInfo {
            code: Some(1),
            signal: None,
        },
        StopReason::Exited,
    );
    let e = c.error.expect("error");
    assert_eq!(e.kind, ErrorKind::WorkerExit);
    assert!(
        e.message.contains("exceeded your current quota"),
        "{}",
        e.message
    );
    // Even with exit 0 it is not a success.
    let c = classify(&d, EXIT_0, StopReason::Exited);
    assert_eq!(c.error.map(|e| e.kind), Some(ErrorKind::WorkerError));
}

#[test]
fn every_fixture_line_is_json() {
    for f in [
        "claude/read_only_ok.jsonl",
        "claude/auth_error.jsonl",
        "claude/real_invalid_key.jsonl",
        "codex/read_only_ok.jsonl",
        "codex/turn_failed.jsonl",
    ] {
        for line in fixture(f).split(|b| *b == b'\n').filter(|l| !l.is_empty()) {
            serde_json::from_slice::<serde_json::Value>(line)
                .unwrap_or_else(|e| panic!("{f}: {e}"));
        }
    }
}

#[test]
fn agy_read_only_ok() {
    let (events, d) = decode(AgyDecoder::default(), &fixture("agy/read_only_ok.jsonl"));
    assert_eq!(d.session_id.as_deref(), Some("conv-0001"));
    assert_eq!(d.model.as_deref(), Some("gemini-example"));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, AgentEvent::ToolCall { name, .. } if name == "read_file"))
    );
    assert!(events.contains(&AgentEvent::ToolResult { ok: true }));
    assert_eq!(d.usage.input_tokens, Some(30384));
    assert_eq!(d.usage.reasoning_tokens, Some(120));
    assert_eq!(d.usage.cost_usd, None);
    let c = classify(&d, EXIT_0, StopReason::Exited);
    assert!(c.error.is_none(), "{:?}", c.error);
    assert_eq!(c.summary_source, SummarySource::Block);
    assert!(c.summary.contains("login()"));
}

#[test]
fn agy_auth_required_is_an_error() {
    let (_, d) = decode(AgyDecoder::default(), &fixture("agy/auth_required.jsonl"));
    let exit_1 = ExitInfo {
        code: Some(1),
        signal: None,
    };
    let c = classify(&d, exit_1, StopReason::Exited);
    let e = c.error.expect("error");
    assert_eq!(e.kind, ErrorKind::WorkerExit);
    assert!(
        e.message.contains("authentication required"),
        "{}",
        e.message
    );
    // Exit 0 with the same output is still a worker error.
    let c = classify(&d, EXIT_0, StopReason::Exited);
    assert_eq!(c.error.expect("error").kind, ErrorKind::WorkerError);
}

#[test]
fn opencode_read_only_ok() {
    let (events, d) = decode(
        OpencodeDecoder::default(),
        &fixture("opencode/read_only_ok.jsonl"),
    );
    assert_eq!(d.session_id.as_deref(), Some("ses_0001"));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, AgentEvent::ToolCall { name, .. } if name == "read"))
    );
    assert_eq!(d.usage.input_tokens, Some(9120));
    assert_eq!(d.usage.output_tokens, Some(100));
    assert_eq!(d.usage.cache_read_tokens, Some(9000));
    assert_eq!(d.usage.cache_write_tokens, Some(9000));
    assert_eq!(d.usage.cost_source, CostSource::Reported);
    assert!((d.usage.cost_usd.unwrap_or(0.0) - 0.003).abs() < 1e-9);
    let c = classify(&d, EXIT_0, StopReason::Exited);
    assert!(c.error.is_none(), "{:?}", c.error);
    assert_eq!(c.summary_source, SummarySource::Block);
}

#[test]
fn omp_read_only_ok_and_error() {
    let (events, d) = decode(OmpDecoder::default(), &fixture("omp/read_only_ok.jsonl"));
    assert_eq!(d.model.as_deref(), Some("gpt-example"));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, AgentEvent::ToolCall { name, .. } if name == "read"))
    );
    assert_eq!(d.usage.input_tokens, Some(4000));
    assert_eq!(d.usage.cost_usd, Some(0.0048));
    let c = classify(&d, EXIT_0, StopReason::Exited);
    assert!(c.error.is_none(), "{:?}", c.error);
    assert!(c.summary.contains("login()"));

    let (_, d) = decode(OmpDecoder::default(), &fixture("omp/prompt_error.jsonl"));
    let c = classify(&d, EXIT_0, StopReason::Exited);
    let e = c.error.expect("error");
    assert_eq!(e.kind, ErrorKind::WorkerError);
    assert!(e.message.contains("401"), "{}", e.message);
}
