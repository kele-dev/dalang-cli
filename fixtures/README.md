# Fixtures

Recorded stdout of each CLI, one JSON event per line, used by the decoder tests in
`crates/dalang-adapters/tests/fixtures.rs` and by the fake CLIs in `crates/dalang-testkit`.

`claude/real_invalid_key.jsonl` is a real recording: Claude Code 2.1.353 started by
`dalang run` with `--bare` and an invalid `ANTHROPIC_API_KEY` (2026-12-21). Only the init
line was trimmed to its main fields and its model name replaced.

The other v0.0 files are **synthetic**: they follow the event shapes in the official docs
(Claude Code headless and stream-json output, Codex non-interactive mode, read
2026-12-21) but were not captured from a real run, because no API key was available when
they were written. The conformance workflow (`.github/workflows/conformance.yml`) records
real output; replace these files with real recordings once it has run.
