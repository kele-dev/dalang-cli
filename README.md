# Dalang CLI

Dalang CLI (`dalang`) is a local orchestrator that lets any coding CLI hand tasks to other
coding CLIs (Claude Code, Codex CLI, Antigravity CLI, OpenCode, omp) and pick the cheapest
CLI and model that can do each task. It is one Rust binary with three entry points: the
`dalang` command, an MCP server (`dalang mcp`, from v0.1) and thin per-CLI skills.

**Rule number one: Dalang never breaks a provider's terms of service.** It never reads,
copies, stores or proxies any CLI's credentials, and it only uses a subscription login
where the provider's terms allow it (see [ToS policy](#tos-policy)).

Status: **v0.0 spike**. Nothing is released yet.

## What v0.0 does

`dalang run` runs one read-only task (explore, review or research) on Claude Code or Codex
CLI, supervises the process tree, and returns a normalized result.

```sh
export ANTHROPIC_API_KEY=...          # Anthropic Console key, for Claude Code workers
dalang run --cli claude --kind review "Explain how auth works in this repo"

export CODEX_API_KEY=...              # or OPENAI_API_KEY
dalang run --cli codex --json "List the public functions in src/auth.rs" > result.json

# Codex with your ChatGPT login (opt-in, personal use, 1 task at a time)
dalang run --cli codex --auth subscription "Summarize the README"
```

| Flag | Default | Meaning |
| --- | --- | --- |
| `--cli` | (required) | `claude` or `codex` |
| `--kind` | `explore` | `explore`, `review` or `research` (write kinds come in v0.2) |
| `--model` | CLI default | Model name passed to the CLI |
| `--auth` | `api_key` | `api_key` or `subscription` |
| `-C, --cwd` | current folder | Working directory of the worker |
| `--json` | off | Print `result.json` instead of the summary |
| `--timeout` | `900` | Total limit in seconds |
| `--idle-timeout` | `120` | Seconds without output before the worker is stopped |
| `--grace` | `10` | Seconds between the soft stop and the hard kill |

The goal can also come from stdin (`echo "..." | dalang run --cli codex`).

Every task gets a folder in the data directory (`DALANG_DATA_DIR`, or the OS data folder:
`%LOCALAPPDATA%\kele\dalang\data` on Windows, `~/Library/Application Support/dev.kele.dalang`
on macOS, `~/.local/share/dalang` on Linux):

| File in `runs/<task_id>/` | Contents |
| --- | --- |
| `spec.json` | The task spec (`dalang.spec/v0`) |
| `prompt.txt` | The prompt sent on stdin (`dalang.prompt/v0`) |
| `events.jsonl` | The CLI's stdout as is |
| `stderr.log` | The CLI's stderr |
| `result.json` | The normalized result (`dalang.result/v0`) |

### Exit codes

| Code | Meaning | `error.kind` |
| --- | --- | --- |
| 0 | Done | |
| 1 | The worker ran but failed | `worker_error`, `worker_exit`, `empty_output`, `worker_blocked` |
| 2 | Bad flags, input or config | `usage`, `config` |
| 3 | Refused by a Dalang rule | `tos_denied`, `subscription_busy`, `recursion` |
| 4 | Worker not available | `cli_not_found`, `auth_missing`, `spawn_failed` |
| 5 | Dalang internal error | `io`, `internal` |
| 124 | Time limit | `timeout_total`, `timeout_idle` |
| 130 | Ctrl+C | `cancelled` |

With `--json`, `result.json` is printed even on failure (except flag errors from the parser).

## Release binaries

[dist](https://github.com/axodotdev/cargo-dist) (`dist-workspace.toml`,
`.github/workflows/release.yml`) builds `dalang` for Linux (x86_64, arm64), macOS (Intel,
Apple silicon) and Windows (x86_64), plus a shell and a PowerShell installer.

- Every pull request builds all five binaries and keeps them as workflow artifacts; no
  GitHub Release is made.
- Pushing a version tag (`v0.1.0`, matching the version in `Cargo.toml`) builds them again
  and publishes a GitHub Release with the archives, checksums and installers.
- The installers download from GitHub Releases, so they only work without a login once the
  repository is public. While it is private, download a release with
  `gh release download <tag> -R kele-dev/dalang-cli`.

## ToS policy

The policy table is compiled into the binary (`crates/dalang-core/src/policy.rs`) and only
changes with a release. Terms were last read on 2026-12-21. This is a reading of each
provider's public terms, not legal advice.

| CLI | API key | Subscription when Dalang starts it |
| --- | --- | --- |
| Claude Code | Yes, always `--bare` + `ANTHROPIC_API_KEY` | No. Use your subscription in your own interactive Claude Code session instead |
| Codex CLI | Yes (`CODEX_API_KEY`) | Opt-in, personal use, 1 task at a time |
| Antigravity CLI | (v0.1) | Opt-in, personal use, 1 task at a time |
| OpenCode | (v0.1) | No |
| omp | (v0.1) | No |

- The login mode is decided by Dalang, never guessed: `api_key` unless you pass
  `--auth subscription`. A missing key is an error (`auth_missing`); Dalang never falls
  back to a subscription login.
- In subscription mode Dalang passes no key and the CLI uses its own saved login. Dalang
  cannot see which login that is, so the run is always treated as a subscription run.
- Subscription mode is refused when the table is more than 90 days old, and when `CI` or
  `GITHUB_ACTIONS` is set.
- Workers start from an empty environment. `CLAUDE_CODE_OAUTH_TOKEN`,
  `ANTHROPIC_AUTH_TOKEN` and other CLIs' keys are never passed on.
- There is no flag or config to loosen any of this.

## Process supervision

No process of a worker's tree outlives its task. On Unix the worker leads a new process
group; on Windows it runs in a Job Object that kills everything when it closes. A stop
sends SIGINT (Unix) or CTRL_BREAK (Windows) to the group first, then kills the whole tree
after the grace period. Prompts go on stdin, never in arguments, so user text never meets
the Windows `.cmd` argument rules (CVE-2024-24576).

## Workspace

| Crate | Role |
| --- | --- |
| `dalang-core` | Task spec, events, result, error kinds and exit codes, ToS policy, prompt template. No IO. |
| `dalang-adapters` | Claude Code and Codex adapters: build the command, decode the JSONL. No IO. |
| `dalang-proc` | Spawn, watch, time limits, stop the process tree. |
| `dalang-cli` | The `dalang` binary. |
| `dalang-testkit` | Test worker and fake CLIs (not published). |

Rust 1.88 or newer (process-wrap 11).

## Testing

```sh
cargo test --workspace
```

CI runs format, clippy and tests on Windows, macOS and Linux, plus an MSRV check. Tests use
fake `claude` and `codex` binaries, so they need no API key. Decoder fixtures in
`fixtures/` are mostly synthetic (built from the official docs); see `fixtures/README.md`.

To test against the real CLIs, add the repository secrets `ANTHROPIC_API_KEY` and
`CODEX_API_KEY` and run the **Conformance (real CLIs)** workflow by hand. It spends a little
API credit per run.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for
inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed
as above, without any additional terms or conditions.
