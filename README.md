# Sasori CLI

Sasori CLI (`sasori`) is a local orchestrator that lets any coding CLI hand tasks to other
coding CLIs (Claude Code, Codex CLI, Antigravity CLI, OpenCode, omp) and pick the cheapest
CLI and model that can do each task. It is one Rust binary with three entry points: the
`sasori` command, an MCP server (`sasori mcp`, from v0.1) and thin per-CLI skills.

**Rule number one: Sasori never breaks a provider's terms of service.** It never reads,
copies, stores or proxies any CLI's credentials, and it only uses a subscription login
where the provider's terms allow it (see [ToS policy](#tos-policy)).

Status: **v0.1.1**, the first release under the name Sasori CLI. Read-only tasks only; write tasks come in v0.2.

## Install

One line, no Rust or build tools needed. The installer picks the build for your system,
checks its SHA-256, puts `sasori` on your `PATH` and needs no admin rights.

```sh
# macOS, Linux
curl -fsSL https://raw.githubusercontent.com/kele-dev/sasori-cli/main/install/install.sh | sh
```

```powershell
# Windows, PowerShell
powershell -ExecutionPolicy Bypass -c "irm https://raw.githubusercontent.com/kele-dev/sasori-cli/main/install/install.ps1 | iex"
```

```bat
:: Windows, cmd
curl.exe -fsSL https://raw.githubusercontent.com/kele-dev/sasori-cli/main/install/install.ps1 -o "%TEMP%\sasori-install.ps1" && powershell -NoProfile -ExecutionPolicy Bypass -File "%TEMP%\sasori-install.ps1"
```

What it prints:

```text
       ,--.     sasori installer
      /    \    one CLI gives the orders, the others do the work
      v     |   github.com/kele-dev/sasori-cli
 >=<(oooo)__/

> detected macOS (aarch64-apple-darwin)
> latest release: v0.1.1
> downloading sasori-cli-aarch64-apple-darwin.tar.xz
> checksum verified
> installed ~/.local/bin/sasori
> added ~/.local/bin to PATH in ~/.zshrc
! open a new terminal, or run: . ~/.zshrc

ready. run 'sasori' to get started.
```

| Variable | Default | Meaning |
| --- | --- | --- |
| `SASORI_VERSION` | latest release | Tag to install, for example `v0.1.1` |
| `SASORI_INSTALL_DIR` | `~/.local/bin`, or `%LOCALAPPDATA%\Programs\sasori\bin` on Windows | Where the binary goes |
| `SASORI_NO_MODIFY_PATH` | unset | Leave your shell profile or user `PATH` alone |
| `GITHUB_TOKEN` / `GH_TOKEN` | `gh auth token` if `gh` is signed in | Needed while the repository is private |

**While the repository is private** the one-liners above can't download anything without a
login. Use one of these instead:

- **Windows:** download `sasori-cli-x86_64-pc-windows-msvc.msi` from the
  [latest release](https://github.com/kele-dev/sasori-cli/releases/latest) while signed in
  to GitHub and run it. It installs `sasori.exe` and adds it to `PATH`.
- **Any system with the GitHub CLI signed in** (`gh auth login`):

  ```sh
  gh api -H "Accept: application/vnd.github.raw" repos/kele-dev/sasori-cli/contents/install/install.sh | sh
  ```

  ```powershell
  gh api -H "Accept: application/vnd.github.raw" repos/kele-dev/sasori-cli/contents/install/install.ps1 | Out-String | iex
  ```

- **By hand:** download the `.zip` (Windows) or `.tar.xz` (macOS, Linux) for your system from
  the release, unpack it and put `sasori` on your `PATH`. On macOS, run
  `xattr -d com.apple.quarantine sasori` once, because a browser download of an unsigned
  binary is blocked.

The binaries are not code-signed yet, so Windows SmartScreen may warn the first time the MSI
runs ("More info", then "Run anyway").

## Moving from Dalang

This project was called Dalang CLI (`dalang`) up to v0.1.0. If you installed that version:

1. **Install `sasori`** with the one-liner above. On Windows the new MSI removes the old
   Dalang MSI install by itself.
2. **Remove the old binary** if you used a one-line installer:
   `rm ~/.local/bin/dalang` on macOS and Linux, or delete
   `%LOCALAPPDATA%\Programs\dalang` and its entry in your user `PATH` on Windows.
3. **Register the MCP server again** under the new name:

   ```sh
   claude mcp remove dalang && claude mcp add sasori -- sasori mcp
   codex mcp remove dalang && codex mcp add sasori -- sasori mcp
   ```

4. **Rename your environment variables** from `DALANG_*` to `SASORI_*` (for example
   `DALANG_EXPERIMENTAL` becomes `SASORI_EXPERIMENTAL`). The old names are not read.
5. **Optional: keep your task history** by moving the old data folder to the new one before
   the first `sasori` run. Otherwise you can delete it.

   | System | Old folder | New folder |
   | --- | --- | --- |
   | Windows | `%LOCALAPPDATA%\kele\dalang` | `%LOCALAPPDATA%\kele\sasori` |
   | macOS | `~/Library/Application Support/dev.kele.dalang` | `~/Library/Application Support/dev.kele.sasori` |
   | Linux | `~/.local/share/dalang` | `~/.local/share/sasori` |

## What it does now

`sasori run` runs one read-only task (explore, review or research) on a worker CLI,
supervises the process tree, and returns a normalized result. `sasori mcp` offers the same
as MCP tools, so a main CLI (Claude Code, Codex or any MCP client) can hand a review to
another CLI. Every task is recorded in `state.db`.

```sh
export ANTHROPIC_API_KEY=...          # Anthropic Console key, for Claude Code workers
sasori run --cli claude --kind review "Explain how auth works in this repo"

export CODEX_API_KEY=...              # or OPENAI_API_KEY
sasori run --cli codex --json "List the public functions in src/auth.rs" > result.json

# Codex with your ChatGPT login (opt-in, personal use, 1 task at a time)
sasori run --cli codex --auth subscription "Summarize the README"
```

| Flag | Default | Meaning |
| --- | --- | --- |
| `--cli` | (required) | `claude` or `codex` (`agy`, `opencode`, `omp` are experimental) |
| `--kind` | `explore` | `explore`, `review` or `research` (write kinds come in v0.2) |
| `--model` | CLI default | Model name passed to the CLI |
| `--auth` | `api_key` | `api_key` or `subscription` |
| `-C, --cwd` | current folder | Working directory of the worker |
| `--json` | off | Print `result.json` instead of the summary |
| `--experimental` | off | Allow an experimental adapter for this run |
| `--timeout` | `900` | Total limit in seconds |
| `--idle-timeout` | `120` | Seconds without output before the worker is stopped |
| `--grace` | `10` | Seconds between the soft stop and the hard kill |

The goal can also come from stdin (`echo "..." | sasori run --cli codex`).

### Other commands

| Command | What it does |
| --- | --- |
| `sasori mcp` | MCP server on stdio with `sasori_workers`, `sasori_delegate`, `sasori_result`, `sasori_cancel` |
| `sasori result <task_id> [--json]` | Status and result of a task, from any Sasori process |
| `sasori cancel <task_id>` | Asks the process that owns a task to stop it (checked every second) |
| `sasori workers [--json]` | Installed worker CLIs, allowed login modes, tokens today. Never shows key values |

## Use it from your main CLI (MCP)

```sh
# Claude Code as the main CLI
claude mcp add sasori -- sasori mcp

# Codex as the main CLI
codex mcp add sasori -- sasori mcp
```

The server needs the worker keys in its own environment (for example `CODEX_API_KEY` when
Claude Code delegates to Codex, `ANTHROPIC_API_KEY` when Codex delegates to Claude Code).
Check how your main CLI passes environment variables to MCP servers. Keys are never sent
through MCP and never shown by `sasori_workers`.

| Tool | Input | Notes |
| --- | --- | --- |
| `sasori_workers` | none | Call once per session |
| `sasori_delegate` | `goal`, `kind`, `worker`, optional `model`, `auth`, `cwd`, `wait_secs` (default 120), `timeout_secs`, `idle_timeout_secs` | Returns the result, or a task id when it takes longer than `wait_secs` |
| `sasori_result` | `task_id`, optional `wait_secs` | Works for tasks of other Sasori processes too |
| `sasori_cancel` | `task_id` | Soft stop, then the whole process tree is killed |

At most 4 tasks run at once per server, 2 per CLI with an API key and 1 per CLI with a
subscription; the rest wait as `queued`. The worker's summary comes back fenced and marked
as data, because a worker can read files or pages that contain prompt injection. When the
server is started from inside a worker (`SASORI_DEPTH` set), it refuses to delegate.

For read-only tasks in a git repository, Sasori compares `git status` before and after the
run and adds a warning to the result when files changed. It only detects; it never undoes.

Every task gets a folder in the data directory (`SASORI_DATA_DIR`, or the OS data folder:
`%LOCALAPPDATA%\kele\sasori\data` on Windows, `~/Library/Application Support/dev.kele.sasori`
on macOS, `~/.local/share/sasori` on Linux):

| File in `runs/<task_id>/` | Contents |
| --- | --- |
| `spec.json` | The task spec (`sasori.spec/v0`) |
| `prompt.txt` | The prompt sent on stdin (`sasori.prompt/v0`) |
| `events.jsonl` | The CLI's stdout as is |
| `stderr.log` | The CLI's stderr |
| `result.json` | The normalized result (`sasori.result/v0`) |

`state.db` (SQLite, in the same data folder) indexes every task (`tasks`), its worker run
(`runs`) and its tokens (`usage`). It is a helper: if it cannot be opened, `sasori run`
still works. A task whose owner process died is marked `orphaned` the next time Sasori starts.

### Exit codes

| Code | Meaning | `error.kind` |
| --- | --- | --- |
| 0 | Done | |
| 1 | The worker ran but failed | `worker_error`, `worker_exit`, `empty_output`, `worker_blocked` |
| 2 | Bad flags, input or config | `usage`, `config` |
| 3 | Refused by a Sasori rule | `tos_denied`, `subscription_busy`, `recursion` |
| 4 | Worker not available | `cli_not_found`, `auth_missing`, `spawn_failed`, `adapter_disabled` |
| 5 | Sasori internal error | `io`, `internal`, `orphaned` |
| 124 | Time limit | `timeout_total`, `timeout_idle` |
| 130 | Ctrl+C | `cancelled` |

With `--json`, `result.json` is printed even on failure (except flag errors from the parser).

## Release binaries

[dist](https://github.com/axodotdev/cargo-dist) (`dist-workspace.toml`,
`.github/workflows/release.yml`) builds `sasori` for Linux (x86_64, arm64), macOS (Intel,
Apple silicon) and Windows (x86_64), plus a Windows MSI. The one-line installers live in
`install/` and download from the GitHub Release.

- Every pull request builds all five binaries and keeps them as workflow artifacts; no
  GitHub Release is made.
- Pushing a version tag (`v0.1.1`, matching the version in `Cargo.toml`) builds them again
  and publishes a GitHub Release with the archives, checksums and installers. The release
  notes come from the matching section of `CHANGELOG.md`.
- `install/install.sh` and `install/install.ps1` read the release from the GitHub API, so
  without a token they only work once the repository is public. The MSI works from a
  downloaded file. While the repository is private, `gh release download <tag> -R
  kele-dev/sasori-cli` also works.

## ToS policy

The policy table is compiled into the binary (`crates/sasori-core/src/policy.rs`) and only
changes with a release. Terms were last read on 2026-12-21. This is a reading of each
provider's public terms, not legal advice.

| CLI | API key | Subscription when Sasori starts it |
| --- | --- | --- |
| Claude Code | Yes, always `--bare` + `ANTHROPIC_API_KEY` | No. Use your subscription in your own interactive Claude Code session instead |
| Codex CLI | Yes (`CODEX_API_KEY`) | Opt-in, personal use, 1 task at a time |
| Antigravity CLI | No: its headless docs describe only its own login | Opt-in, personal use, 1 task at a time (the only mode) |
| OpenCode | Yes, the key of the model's provider | No |
| omp | Yes, the key of the model's provider | No |

- The login mode is decided by Sasori, never guessed: `api_key` unless you pass
  `--auth subscription`. A missing key is an error (`auth_missing`); Sasori never falls
  back to a subscription login.
- In subscription mode Sasori passes no key and the CLI uses its own saved login. Sasori
  cannot see which login that is, so the run is always treated as a subscription run.
- Subscription mode is refused when the table is more than 90 days old, and when `CI` or
  `GITHUB_ACTIONS` is set.
- Workers start from an empty environment. `CLAUDE_CODE_OAUTH_TOKEN`,
  `ANTHROPIC_AUTH_TOKEN`, `ANTHROPIC_OAUTH_TOKEN` and other CLIs' keys are never passed on.
- There is no flag or config to loosen any of this.

## Experimental adapters

Antigravity (`agy`), OpenCode and omp are in, but off by default: their interfaces were
read from docs and source code and have not run for real yet. Turn them on with
`SASORI_EXPERIMENTAL=agy,opencode,omp` (or `all`) in the environment of `sasori mcp`, or
`--experimental` on `sasori run`.

| CLI | Command | How Sasori keeps it within the rules |
| --- | --- | --- |
| Antigravity | `agy --input-format stream-json --output-format stream-json --sandbox`, prompt as one stdin event | Runs only with `--auth subscription` (its own login, never read by Sasori), 1 at a time, off in CI. No `--dangerously-skip-permissions`; headless mode refuses actions your settings do not allow |
| OpenCode | `opencode run --format json --agent plan --model provider/model`, prompt on stdin | API key of the model's provider only (`anthropic`, `openai`, `google`, `openrouter`). `OPENCODE_DB=:memory:` and empty Sasori-owned config and XDG folders, so no saved login or login plugin is found. Never `--auto` |
| omp | `omp --mode rpc --no-session --no-ui --no-tools --tools read,grep,find --approval-mode always-ask --model provider/model` | API key of the model's provider only. `PI_CODING_AGENT_DIR` and XDG folders point to empty Sasori-owned folders (omp keeps logins in agent.db there). Stdin stays open until omp's `prompt_result` |

## Process supervision

No process of a worker's tree outlives its task. On Unix the worker leads a new process
group; on Windows it runs in a Job Object that kills everything when it closes. A stop
sends SIGINT (Unix) or CTRL_BREAK (Windows) to the group first, then kills the whole tree
after the grace period. Prompts go on stdin, never in arguments, so user text never meets
the Windows `.cmd` argument rules (CVE-2024-24576).

## Workspace

| Crate | Role |
| --- | --- |
| `sasori-core` | Task spec, events, result, error kinds and exit codes, ToS policy, prompt template. No IO. |
| `sasori-adapters` | One adapter per CLI (Claude Code, Codex, Antigravity, OpenCode, omp): build the command, decode the JSONL. No IO. |
| `sasori-proc` | Spawn, watch, time limits, stop the process tree. |
| `sasori-store` | `state.db`: task index, run log, token use. |
| `sasori-runner` | The flow of one task, shared by `sasori run` and the MCP server. |
| `sasori-mcp` | The MCP server (rmcp). |
| `sasori-cli` | The `sasori` binary. |
| `sasori-testkit` | Test worker and fake CLIs (not published). |

Rust 1.89 or newer (rusqlite 0.44).

## Testing

```sh
cargo test --workspace
```

CI runs format, clippy and tests on Windows, macOS and Linux, plus an MSRV check. Tests use
fake worker binaries, so they need no API key. The MCP tests drive the server through an
in-memory transport: Claude Code and Codex ask each other for a review against the fakes. Decoder fixtures in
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
