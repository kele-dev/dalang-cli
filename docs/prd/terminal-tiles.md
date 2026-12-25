# Terminal tiles: watch the workers next to the main agent

## Goal

The **Terminal** tab shows at least three tiles at once: a large one with the main agent's
terminal, and small ones stacked beside it, one per helper of the Tim, where the user follows what
that worker does while it codes. The user asked for this on 2026-12-25 and approved the points
marked (user).

## Non-goals

- Typing into a worker's tile (user). Workers run without an interactive screen, so that Mandor can
  limit, price and undo their work. Tasks are sent from the conversation or by the main agent.
- Live changed lines for `codex exec`: it reports only the path of a changed file. The diff is in the
  task's card when it ends. Reading the worktree while a worker runs is a later step.
- Moving tiles around, closing them, or more than one main agent.

## Decisions

1. **Layout** (user). Main agent on the left, the workers stacked on the right, top and bottom. Start
   sizes: 62% for the main agent, equal heights on the right. Both kinds of divider can be dragged and
   moved with the arrow keys (`role="separator"`), and the sizes are kept with the other window
   preferences. No tile gets smaller than 240 x 120 px.
2. **Narrow.** When the middle column is under 720 px wide, the main agent is on top (55%) and the
   workers are side by side below it.
3. **At least two worker tiles.** One per helper, in the order of the Tim (three helpers, three
   tiles). With fewer than two helpers, a tile `Pekerja lain` fills up; with none, a second one says
   how to add a helper to the Tim.
4. **Which task goes where.** A task from the window goes to the tile of its agent. A task that came
   through MCP (from the main agent, for example) carries the name of a CLI and not of a helper: it
   goes to the helper with the same CLI whose role fits its kind, else to the first helper with that
   CLI, else to `Pekerja lain`, which then appears also in a Tim with two or three helpers.
5. **A tile reads like a terminal.** Monospace, newest at the bottom, the last 5 tasks of the agent
   from this session one after the other. Each starts with `> goal` and ends with one line on how
   it ended and how long it took. It follows the bottom until the user scrolls up; then a button
   `Ke bawah` appears. At most 500 lines are drawn per tile.
6. **What a line shows.** Messages whole; reasoning muted; a tool call as `$ command` for shells and
   `name detail` for the rest; for a shell the last 12 lines of its output, for other tools only
   `N baris`; changed lines with `-` and `+` in red and green, at most 20; a failed call says
   `gagal`. A new run of the ladder, an approval and an error get their own line.
7. **Plain text only.** Svelte draws text nodes. No `{@html}`, no xterm for the workers: output of a
   command may hold escape sequences, and they are removed in Rust before the event leaves the
   adapter.
8. **Output travels in the event, bounded.** The adapters already read it and throw it away. At most
   the last 40 lines and 4,000 characters per call, and the count of all lines. It goes to the window
   only: the MCP server does not send it to the main CLI, and nothing new is stored on disk
   (`events.jsonl` has the raw text already).
9. **An approval can be answered in the tile**, with the same card as in the conversation. `Batalkan`
   is in the head of a tile while its task runs.

## Rules for every task

The rules of docs/prd/daily-use.md hold: no `unwrap`/`expect` outside tests, comments say why,
`cargo fmt`, clippy clean with `-D warnings`, window text Indonesian, code and docs English, no em
dashes, no existing assertion weakened (adding a new field to an expected event is fine), tests use a
temporary data folder.

## Tasks

### T1 Output and changed lines in the events

Files: `crates/mandor-core/src/event.rs`, `crates/mandor-adapters/src/{claude, codex, codex_app, omp,
opencode, agy, lib}.rs`, `crates/mandor-adapters/tests/fixtures.rs`, and the places that write out or
match the events (`mandor-core/src/outcome.rs`, `mandor-mcp/src/{lib, forward}.rs`, `mandor-testkit/tests`).

```rust
ToolCall { name, detail, call_id: Option<String>, diff: Option<String> }
ToolResult { ok, call_id: Option<String>, output: Option<ToolOutput> }
FileChange { path, change, diff: Option<String> }
pub struct ToolOutput { pub text: String, pub lines: u32 } // the end of the output; all lines
```

The new fields are left out of the JSON when empty. `ToolOutput::from_raw(&str) -> Option<Self>`
removes escape sequences and control characters (tab and line break stay), keeps what follows the last
`\r` of a line, applies the limits of decision 8 without splitting a character, and gives `None` for
blank text. `call_id` pairs a result with its call, because Claude Code runs tools side by side.

- Claude Code: `tool_use.id`, `tool_result.tool_use_id`; `content` is a text or a list of blocks (only
  the `text` ones count). `diff` for `Edit` and `MultiEdit` from `old_string` and `new_string`, for
  `Write` from `content`: each line with `-` or `+` before it, at most 20 lines and 2,000 characters.
- Codex: item `id`, `aggregated_output`. Through the app server: the output of a command and the `diff`
  of a file change, when the item has them.
- omp and opencode: what their fixtures show; else `None`. agy: `None`.

Tests: `from_raw` (colors, a progress bar with `\r`, limits, blank); one per CLI against its fixture;
two tools side by side; an edit and a write; an MCP client gets no output.

### T2 The tiles

Files: `app/src/lib/{api.ts, store.svelte.ts, tiles.ts (new), WorkerTile.svelte (new),
TerminalTiles.svelte (new), TerminalView.svelte, Conversation.svelte}`, `app/tests/tiles.test.mjs` (new).

- `tiles.ts`, pure: `tilesOf(helpers, mentions, tasks)` (decisions 3 and 4), `linesOf(steps, ...)`
  (decisions 5 and 6, with the pairing by `call_id`; without an id a result belongs to the oldest
  open call), `clampSizes`.
- `TerminalTiles.svelte` holds the layout and the dividers; `TerminalView.svelte` stays the main agent's
  tile. Its session must live on when the tab, the layout or a size changes, and xterm must fit after
  each of them.
- `store.svelte.ts`: a task keeps its newest 2,000 steps instead of its first ones (approval requests and
  messages from the user are never dropped, and the count of tool calls stays right), and drops the
  `output` and `diff` of steps older than the newest 300.

Tests: which tile a task gets (window, MCP with a fitting role, MCP with only the CLI, no match), one, two
and three helpers and none, the lines of every event, parallel calls, the limits.

### T3 Texts and check

README (the Terminal tab in the app section), CHANGELOG. Then a check of the window without Tauri with
pictures: two helpers with running tasks, three helpers, an MCP task, narrow, an approval, dragged dividers.

## Risks

- **A lot of events:** a busy worker can send many per second. The drawn lines are bounded, and output
  is cut before it reaches the window.
- **Secrets in output:** a command can print one. The tile shows it only on this computer, as a
  terminal would; `events.jsonl` has held the same text since v0.1.
- **Real CLIs:** the shapes come from fixtures. A run with a real login shows whether they hold.
