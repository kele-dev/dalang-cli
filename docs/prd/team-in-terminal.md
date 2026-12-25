# The main agent in the terminal knows the team

## Problem

The Terminal tab runs a plain Claude Code or Codex. It does not know that the folder has a team, so
"ask @reviewer" makes it look for a session of that name. Even with `mandor mcp` set up by hand, a
task can name only a CLI (`agy`), not `@reviewer`, and an old `mandor` on PATH may not reach the app.

## Goal

In the Terminal tab, without any setup, the user can say "ask @reviewer to review the last commit".
The main agent sends the task to that helper, with the CLI, model and login of the team, and the
task shows in that helper's tile.

## Not in this change

- The main agent does not answer in the Conversation tab.
- Mandor still types nothing into the terminal and still reads nothing from its screen.
- Windows only, like the pipe. Elsewhere the terminal starts as before.

## Decisions

1. **The app's own program is the MCP server**: `mandor-dev.exe mcp`. It always has the version of
   the app, and no `mandor` command has to be installed.
2. **The connection is given for one session**, with the CLI's own options (`--mcp-config <file>` for
   Claude Code, `-c mcp_servers.mandor...` for Codex). No settings file of the user is changed. The
   options do not touch how the CLI logs in.
3. **The app resolves the name**, with the same `resolve_mention` and team check as the window. The
   MCP server in the terminal only forwards.
4. **`agent` is a new field** next to `worker`. With `agent`, `worker`, `model` and `auth` must be left
   out: the team decides them, so a model cannot move a helper to another login.
5. **The role holds.** A helper gets the kind of its role. Read-only roles take every read-only kind.
6. **The folder's limits hold.** `/limit` and `/budget` are the upper bound for every task from MCP;
   the caller may ask for less, never for more.

## Interfaces

`crates/mandor-mcp/src/host.rs`, exported from the crate:

```rust
/// A helper of the team of a folder, as the main agent may name it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TeamAgent {
    /// The name to use, as the window shows it: `reviewer2`.
    pub name: String,
    /// The stored name and the team's id, for the host.
    #[serde(skip)]
    pub id: String,
    #[serde(skip)]
    pub team_id: String,
    pub kind: TaskKind,
    pub cli: CliId,
    pub model: Option<String>,
    pub auth: AuthMode,
}

// new in TaskHost
/// The helpers of the folder's team; empty when there is none.
fn team(&self, _cwd: &Path) -> Vec<TeamAgent> { vec![] }
/// The helper that `name` means in the folder's team. `Err` is shown to the caller.
fn agent(&self, _cwd: &Path, _name: &str) -> Result<TeamAgent, String> { Err(NO_TEAM.into()) }
// changed: the helper the caller named, if any
fn queued(&self, _task: &mut Task, _cancel: watch::Sender<bool>, _agent: Option<&TeamAgent>) {}
```

`NO_TEAM`: "agents of a team can be named only while the Mandor app is open; ask the user to open it,
or name a worker instead".

`crates/mandor-term/src/plan.rs`, exported from the crate:

```rust
/// How the main agent reaches the MCP server of the app.
#[derive(Debug, Clone)]
pub struct McpLink {
    /// The app's own program; it serves MCP with the argument `mcp`.
    pub command: PathBuf,
    pub data_dir: PathBuf,
    /// The file for Claude Code's `--mcp-config`.
    pub config_file: PathBuf,
}
pub fn plan(cli, auth, host, cwd, cols, rows, mcp: Option<&McpLink>) -> Result<TermSpec, String>
```

## Tasks

### A. The MCP server knows agents

Files: `crates/mandor-mcp/src/{host.rs,lib.rs,forward.rs}`, `crates/mandor-testkit/tests/{host.rs,pipe.rs}`,
`crates/mandor-cli/tests/forward.rs`.

- `DelegateInput.agent: Option<String>`, documented as: "An agent of the user's Mandor team, for example
  `reviewer` or `reviewer2` (a leading @ is fine). Its CLI, model and login come from the team, so leave
  worker, model and auth out. mandor_workers lists the team."
- `request_from` returns the request and the `Option<TeamAgent>`; both go through `requests_from`,
  `admit_all` and `start` together, and `start` hands the agent to `host.queued`.
- With `agent` set: `worker`, `model` or `auth` set as well is refused with "agent already decides the
  worker, model and auth; leave those out". The host resolves the name for the task's folder. When the
  kind fits neither the agent's kind nor "both read only", refuse with
  "@<name> takes <kind> tasks; send this one with kind <kind> or to another agent". `route` is `None`.
- `mandor_workers` adds `team` (the list) to its JSON and, when it is not empty, this text:
  "Team of this folder:" and one line per helper `- @reviewer2: review, codex, subscription`.
- `INSTRUCTIONS` gets, before the sentence on `mandor_workers`: "The user may have a team of agents in
  the Mandor app, with names such as @reviewer, @reviewer2, @coder, @tester or @researcher. When the
  user names one of them, or asks whether it is there, they mean this team and not a subagent, a session
  or a file: pass the name as agent to mandor_delegate. mandor_workers lists the team of this folder."
- The other implementers of `queued` only take the new parameter.

### B. The terminal passes the connection

Files: `crates/mandor-term/src/{plan.rs,lib.rs}`, `crates/mandor-term/tests/indonesian.rs`.

- Claude Code gets `--mcp-config`, `<config_file>`.
- Codex gets, each after its own `-c`: `mcp_servers.mandor.command=<path>`, `mcp_servers.mandor.args=['mcp']`,
  `mcp_servers.mandor.env.MANDOR_DATA_DIR=<path>`, `mcp_servers.mandor.tool_timeout_sec=660` (longer than
  the longest `wait_secs`). Paths are TOML literal strings: `'...'`, or `'''...'''` when the path has a `'`.
  No double quote may appear in an argument.
- With `None` the arguments stay empty.
- `command_for`: a `.cmd` shim with arguments runs as `cmd /D /C call <shim> <args>`. Without `call`, cmd
  removes the first and the last quote of the line, which breaks two quoted paths. Without arguments
  nothing changes.
- The crate comment says that the only options added are those of the MCP connection.

### C. The app connects the two

Files: `app/src-tauri/src/{main.rs,lib.rs,mcp.rs,rules.rs,terminal.rs,notify.rs}`.

- `main.rs`: when the first argument is `mcp`, call `mandor_dev::serve_mcp()` and exit with its code,
  before anything of Tauri runs. It serves `mandor_mcp::serve_stdio(Runner::new(HostEnv::from_process()))`
  and prints errors to stderr only.
- `mcp::start`: after the pipe is bound, write `<data_dir>/terminal-mcp.json` with
  `{"mcpServers":{"mandor":{"type":"stdio","command":<current exe>,"args":["mcp"],"env":{"MANDOR_DATA_DIR":<data_dir>}}}}`
  and keep the `McpLink` in `PipeState`. When this step fails, the pipe still runs and `fail` gets the error.
- `terminal_open` passes `state.pipe.link()` to `plan`.
- `rules::owner(projects, cwd) -> Option<&Project>`: the project the canonical folder belongs to, by the
  same rules as `folder_rules`.
- `AppHost::team` and `AppHost::agent` find the owner's team, refuse one that fails `check_team`, and
  resolve the name with `resolve_mention`. The errors are English, because the main CLI reads them: the
  folder is not open in Mandor; it has no team; the team does not pass the ToS check; the name is the main
  agent ("that is you; do it yourself"); no such agent, with the names that exist. The logic is a pure
  function of the config, so that it is tested without Tauri.
- `task_info(spec, project, agent)`: with an agent, `agent` is its stored name and `team_id` its team;
  `origin` stays `mcp`.
- `notify::agent_label`: "@reviewer2 via MCP" when the task has a team, "codex via MCP" otherwise.

### D. The window shows it in the right tile

Files: `app/src/lib/{api.ts,tiles.ts,TerminalTiles.svelte,WorkerTile.svelte}`, `app/tests/tiles.test.mjs`.

- `tilesOf`: a task from MCP whose `agent` is a mention of the team goes to that tile; only the others go
  by CLI and role.
- `taskAgentLabel`: "@reviewer2 via MCP" when `isAgentName(agent)`. `TerminalTiles` passes the agent's
  name on instead of the CLI's name then.
- The empty tile says: "No tasks yet. Ask the main agent for @reviewer, or write @reviewer and the task in
  the Conversation tab." and in Indonesian "Belum ada tugas. Minta agen utama memakai @reviewer, atau tulis
  @reviewer dan tugasnya di tab Percakapan."

### E. Documents

`README.md` (the MCP tools table, the terminal in the desktop app chapter, which says that Mandor adds no
flags) and `CHANGELOG.md` (Unreleased).

## Acceptance

1. `@reviewer2`, `reviewer2` and `Reviewer2` reach the second reviewer with its CLI, model and login.
2. `agent` with `worker`, `model` or `auth` is refused, and so is `edit` for a reviewer; nothing starts.
3. An unknown name is refused and the answer names the agents of the team.
4. A subfolder of a project uses the project's team; a folder outside every project has none.
5. The task shows in the tile of `reviewer2`, also when `reviewer` uses the same CLI.
6. Without the app, `agent` is refused with `NO_TEAM`, and tasks with `worker` work as before.
7. A folder that is read only still refuses `@coder`.
8. `mandor-dev.exe mcp` answers `initialize`, `tools/list` and `mandor_workers` on stdio, and opens no window.
9. `codex -c ... mcp list` shows the `mandor` server with the right command for a path with a space.
10. Every check in CI passes.

## Risks

- The main agent may still look elsewhere first. The instructions name the case; a real session shows
  whether that is enough. That run uses the user's account, so it needs their OK.
- Codex calls `-c` deprecated. It still works in 0.180.0; if it goes away, only task B changes.
