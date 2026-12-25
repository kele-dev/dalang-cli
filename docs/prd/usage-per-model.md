# PRD: Pemakaian (v0.5, part 1): tokens per model

Status: design done, no code written. Branch `feat/usage-per-model`, from `main` at `7995546`.

## Goal

Show what the workers used, from the numbers each CLI reports: tokens, and cost where the
CLI gives one, per model, CLI, day and task.

- Window: a **Pemakaian** page in the sidebar, `/usage` opens it, and the status line shows
  today's tokens. Today `/usage` only answers "Halaman Pemakaian datang di v0.5"
  (`app/src/lib/Conversation.svelte`, case `"usage"`).
- Terminal: `mandor usage [--by model|cli|day|task] [--since ...] [--json]`.

This is the base for the rest of v0.5 (price catalog, worker catalog, router, budgets).

## Non-goals (later parts of v0.5)

- No price catalog: a Codex run keeps its cost unknown. `CostSource::Catalog` stays unused.
- No worker catalog, router, escalation or `budget_usd`.
- No OTLP receiver for the user's own Claude Code session.
- No new MCP tool and no change to the MCP tool schemas. No new dependency. No `state.db`
  schema change (`SCHEMA_VERSION` stays 1).

## Decisions

1. **Tokens are split the same way for every CLI before they are added.** The CLIs disagree
   on what "input" and "output" include (table under T1). The report shows new input, cache
   read, cache write and output as parts that never overlap; the total is their sum.
2. **One `usage` row per model.** Claude Code's `result` event has `modelUsage` (one entry per
   model). Its top-level `usage` leaves out subagents, `modelUsage` includes them (docs:
   code.claude.com/docs/en/agent-sdk/cost-tracking). So when `modelUsage` is there, the run's
   total is the sum of its entries, and each entry is its own row. Runs are therefore counted
   with distinct run ids, never with `COUNT(*)`.
3. **Unknown stays unknown.** Nothing is guessed. Every sum says how many runs reported no
   tokens and how many reported no cost.
4. **Days are local days** (the computer's time zone), computed when reading, with SQLite's
   `'localtime'`. The stored `day` column stays UTC and is only used to narrow the search.
   "Tokens today" in `mandor workers` and `mandor_workers` moves to the local day too, so the
   two never disagree. (At UTC+7 the UTC day showed yesterday's tokens until 07:00.)
5. **API key and subscription are never added together in a row.** A USD figure is the CLI's
   own estimate, not a bill; for a subscription it is "perkiraan setara API".
6. The main agent in the **Terminal** tab is not counted: Mandor never reads its screen. The
   page says so.

## Rules for every task

- Edition 2024, MSRV 1.89 for the CLI crates (nothing newer), 1.92 for the app.
- CI runs clippy with `-D warnings`, and the workspace warns on `unwrap_used`, `todo`,
  `dbg_macro` and missing `Debug`. `unwrap`/`expect` are fine in tests only.
- Doc comments in English, window text in Indonesian, command-line text in English: match
  the neighbouring code.
- Do not weaken or delete an existing test. Tests listed here are part of the task.

## T1. Core types (`crates/mandor-core/src`: new `tokens.rs`; `event.rs`, `outcome.rs`, `date.rs`, `lib.rs`)

`event.rs`:

```rust
/// What one model used in a run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelUsage {
    /// The model's name as the CLI reports it.
    pub model: String,
    pub usage: Usage,
}
```

New variant after `AgentEvent::Usage` (tag `model_usage`):

```rust
    /// The run's usage per model, for CLIs that report it. Replaces earlier reports.
    ModelUsage { models: Vec<ModelUsage> },
```

`outcome.rs`: `Decoded` gets `pub usage_by_model: Vec<ModelUsage>`; `apply` replaces it.
Test: a second `ModelUsage` event replaces the first.

`date.rs`: `pub fn parse(s: &str) -> Option<Ymd>` on `Ymd`: exactly `YYYY-MM-DD`, ASCII
digits, and a real date (check by round trip through `days_since_epoch`).
Tests: `"2026-12-21"` ok; `"2026-02-30"`, `"2026-13-01"`, `"26-12-21"`, `"2026-12-21x"`, `""` are `None`.

`tokens.rs`:

```rust
/// Token counts with the same meaning for every CLI. The parts do not overlap.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TokenSplit {
    /// New input: nothing read from or written to the prompt cache.
    pub input: Option<u64>,
    pub cache_read: Option<u64>,
    pub cache_write: Option<u64>,
    /// Everything the model wrote, reasoning included.
    pub output: Option<u64>,
    /// The part of `output` that was reasoning, where the CLI says so.
    pub reasoning: Option<u64>,
}
impl TokenSplit {
    pub fn of(cli: CliId, usage: &Usage) -> Self;
    /// input + cache_read + cache_write + output; `None` when none of them was reported.
    pub fn total(&self) -> Option<u64>;
    /// `None + None` stays `None`, like `Usage::add`.
    pub fn add(&mut self, other: &TokenSplit);
}
```

| CLI | reported input | reported output | source |
| --- | --- | --- | --- |
| claude | without cache | with thinking | Anthropic API usage fields |
| codex | **with** cache | with reasoning | codex-rs `TokenUsage::non_cached_input`; fixture total 1300 = 1200 + 100 |
| agy | without cache | **without** thinking | fixture `total_tokens` 38556 = 30384 + 8000 + 52 + 120 |
| opencode | without cache | **without** reasoning | `TokenUsage.total()` in opencode's `packages/schema/src/token-usage.ts` |
| omp | without cache | with reasoning (never separate) | fixture `totalTokens` 5070 = 4000 + 1000 + 70 |

`of`: for codex, `input` minus `cache_read` and `cache_write` (saturating); for agy and
opencode, `output` plus `reasoning`. Put the table in the module docs.

| Test | input | cache read | cache write | output | reasoning | split input | split output | total |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| claude | 1200 | 9000 | 300 | 210 | - | 1200 | 210 | 10710 |
| codex | 18200 | 12000 | - | 640 | 210 | 6200 | 640 | 18840 |
| agy | 30384 | 8000 | - | 52 | 120 | 30384 | 172 | 38556 |
| opencode | 5 | 1 | 3 | 2 | 1 | 5 | 3 | 12 |
| omp | 4000 | 1000 | 0 | 70 | - | 4000 | 70 | 5070 |
| any, nothing reported | - | - | - | - | - | - | - | `None` |

`lib.rs`: add the module; export `ModelUsage` and `TokenSplit`.

Verify: `cargo test -p mandor-core --locked`

## T2. Result, store rows (`crates/mandor-core/src/result.rs`, `crates/mandor-store/src/lib.rs`, `crates/mandor-runner/src/lib.rs`, `crates/mandor-mcp/src/lib.rs`, `app/src-tauri/src/notify.rs`)

`result.rs`: after `usage`, `#[serde(default, skip_serializing_if = "Vec::is_empty")] pub
usage_by_model: Vec<ModelUsage>`. The other four files build a `WorkerResult`: the runner
sets it from `out.decoded.usage_by_model` in `build_result`; the three tests use `vec![]`.

`mandor-store`:

- `finish` writes one `usage` row per entry of `r.usage_by_model`, or, when that is empty,
  one row from `r.model` and `r.usage` as today. All rows share the run's `run_id`.
- `tokens_for_day(day)` takes a **local** day and counts `COUNT(DISTINCT run_id)`:
  `WHERE date(recorded_at, 'localtime') = ?1 AND day BETWEEN date(?1, '-1 day') AND date(?1, '+1 day')`.
- New:

```rust
/// One row of `usage`: what one run used on one model.
#[derive(Debug, Clone, PartialEq)]
pub struct UsageRow {
    pub task_id: String,
    pub run_id: i64,
    /// Local day the run ended on, `YYYY-MM-DD`.
    pub day: String,
    pub cli: String,
    pub model: Option<String>,
    pub auth_mode: String,
    pub usage: Usage,
}
/// Usage rows of runs that ended on or after a local day (all of them when `None`), oldest first.
pub fn usage_rows(&self, since_day: Option<&str>) -> Result<Vec<UsageRow>>;
/// The local day (`YYYY-MM-DD`) of a time in seconds since the Unix epoch.
pub fn local_day(&self, unix_secs: i64) -> Result<String>;
```

`usage_rows` filter: `?1 IS NULL OR (day >= date(?1, '-1 day') AND date(recorded_at, 'localtime') >= ?1)`;
`COALESCE(run_id, -id)` for the run id; `ORDER BY id`. `local_day`: `SELECT date(?1, 'unixepoch', 'localtime')`.

Tests (use times at 12:00 UTC so the local day is the same in every CI time zone; the
existing `result()` helper ends at 10:01 UTC):

- a result with two models gives two rows with one `run_id`, and `tokens_for_day` says `runs == 1`
  with both models' tokens added;
- `usage_rows(Some(day))` leaves out an earlier day, `usage_rows(None)` has both;
- `local_day(1_797_854_400) == "2026-12-21"`.

`Runner::tokens_today` uses `local_day(now_unix())` instead of the UTC date; fix its comment.

Verify: `cargo test -p mandor-core -p mandor-store -p mandor-runner -p mandor-mcp --locked`

## T3. Claude Code's per-model numbers (`crates/mandor-adapters/src/claude.rs`, `crates/mandor-adapters/tests/fixtures.rs`, new `fixtures/claude/model_usage_ok.jsonl`, `fixtures/README.md`)

`decode_result` reads `modelUsage`: an object keyed by model name; each entry has
`inputTokens`, `outputTokens`, `cacheReadInputTokens`, `cacheCreationInputTokens`, `costUSD`
and sometimes `thinkingTokens` (-> `reasoning_tokens`). Use the key as the name, unchanged;
sort by name.

- Entries present: the `Usage` event carries the sum of the entries' tokens, and
  `total_cost_usd` as the cost (the sum of `costUSD` when it is missing). Then push
  `AgentEvent::ModelUsage`.
- Missing or `{}` (as in `real_invalid_key.jsonl`): exactly as today, no `ModelUsage` event.

New fixture: copy `read_only_ok.jsonl` and give its `result` line
`"total_cost_usd":0.0153` and this `modelUsage`, keeping the old top-level `usage` (1200 in):
`claude-sonnet-4-5` 1200 / out 210 / read 9000 / write 300 / 0.0123, and
`claude-haiku-4-5` 2500 / out 100 / read 0 / write 0 / 0.0030. It stands for a run whose
subagent used a second model. Say in `fixtures/README.md` that it is synthetic, from the docs.

Test: usage is 3700 in, 310 out, 9000 read, 300 write, 0.0153 USD `Reported`; two models,
haiku first. The existing fixture tests stay unchanged and pass.

Verify: `cargo test -p mandor-adapters --locked`

## T4. The report (new `crates/mandor-runner/src/usage.rs`, `crates/mandor-runner/src/lib.rs`)

```rust
pub const USAGE_SCHEMA: &str = "mandor.usage/v0";
/// Tasks listed in a report.
pub const USAGE_TASKS: usize = 20;

pub enum UsagePeriod { /// Today and the days before it, `n` in all.
    LastDays(u32), Since(Ymd), All }

impl Runner {
    pub fn usage_report(&self, period: UsagePeriod) -> Result<UsageReport, MandorError>;
}
```

All report structs derive `Debug, Clone, Serialize`. `UsageSum` is flattened into each row:

- `UsageSum`: `runs`, `runs_without_tokens`, `total_tokens`, `input_tokens`,
  `cache_read_tokens`, `cache_write_tokens`, `output_tokens`, `reasoning_tokens` (from
  `TokenSplit`), `cost_usd`, `runs_without_cost`. Counts are `u64`, the rest `Option`.
- `UsageReport`: `schema`, `since: Option<String>`, `until: String` (today, local), `total`,
  `models`, `clis`, `days`, `tasks`.
- `models`: per `cli`, `model: Option<String>`, `auth_mode`, plus `name` (display name).
- `clis`: per `cli` and `auth_mode`, plus `name`.
- `days`: per local day, oldest first, plus `clis: Vec<{ cli, total_tokens }>` in
  `CliId::ALL` order. Days without runs are left out; the page fills the gaps.
- `tasks`: the `USAGE_TASKS` tasks with the most tokens, plus `task_id`, `cli`, `name`,
  `models: Vec<String>`, `auth_mode`, `day`, and `kind`, `goal`, `cwd`, `state` from
  `Store::get_task`.

Read the rows once with `usage_rows` and add them up in Rust: a set of run ids per group for
`runs`, a run is "without tokens" when none of its rows in the group has a
`TokenSplit::total()`, and "without cost" when none has `cost_usd`. Sort `models`, `clis` and
`tasks` by total tokens, unknown last, then by name so the order is stable. An unknown `cli`
string (a newer Mandor) is skipped, never a panic.

`LastDays(n)`: `since` is today minus `n - 1` days (`Ymd::parse` and day arithmetic; `n`
at least 1). No database: `Err` of kind `Io` that includes `store_warning()`, so the reason
is shown instead of an empty report.

Tests (fill a temporary `state.db` through `Store`, then `Runner::new` on that folder):
Claude with two models plus Codex on an API key plus one Codex run on a subscription that
reported nothing. Check `total.runs`, `runs_without_tokens == 1`, that the Codex row's
input is without its cache, that API key and subscription are separate rows, the task
order, and that `All` includes an older day that `Since` leaves out.

Verify: `cargo test -p mandor-runner --locked`

## T5. `mandor usage` (new `crates/mandor-cli/src/usage.rs`, `crates/mandor-cli/src/lib.rs`, `crates/mandor-testkit/tests/e2e.rs`)

- `Command::Usage(UsageArgs)`: "Show the tokens and cost of worker runs, per model, CLI, day
  or task." `--by` (default `model`), `--since` (default `7d`), `--json` (the whole report,
  pretty; `--by` does not change it).
- `--since`: `today`, `<n>d` (1 to 3650), `all`, or `YYYY-MM-DD`. Anything else is a flag
  error (exit code 2), like `positive_secs`.
- Text: one header line with the first day, one aligned table with INPUT, CACHE READ,
  CACHE WRITE, OUTPUT, TOTAL and COST, a total row, digits grouped with commas, `-` for
  unknown, `(not reported)` for a missing model name. Below it, only when true:
  `3 of 15 runs reported no tokens and are not in the sums.` and
  `Cost covers 12 of 15 runs. It is each CLI's own estimate, not a bill.`
- No runs: `No worker runs since 2026-12-19.` (or `No worker runs yet.` for `all`), exit 0.
  A report error goes to stderr with the error's exit code.

E2e: run the fake `claude` with `model_usage_ok.jsonl`, then `mandor usage --json` has
`total.runs == 1` and two `models`; the text output names both models; `--since x` exits 2.

Verify: `cargo test -p mandor-cli -p mandor-testkit --locked`

## T6. App command (`app/src-tauri/src/commands.rs`, `app/src-tauri/src/lib.rs`)

`usage_report(days: Option<u32>) -> Result<UsageReport, String>` next to `workers_report`,
on a blocking thread; `None` is `All`, otherwise `LastDays`. Register it.

Verify: `cargo clippy -p mandor-dev --all-targets --locked -- -D warnings` (needs `app/dist`: run `npm run build` in `app` first)

## T7. Window

Before writing this brief, load the skills `antislop:antislop`, `antislop:antislop-ui` and
`dataviz`: they decide the look of the chart and tables. Fixed here is what it shows.

Wiring: `app/src/lib/api.ts` (types, also `usage_by_model` on `WorkerResult` and the
`model_usage` event; `usageReport(days)`), `store.svelte.ts` (`View` gets
`"usage"`; `usageToday`, loaded at start and after a task ends), `Sidebar.svelte` (Pemakaian
between Pekerja and Pengaturan), `ui/Icon.svelte` (one line icon), `App.svelte` (title and
page), `Conversation.svelte` (`/usage` opens the page; help "Buka halaman Pemakaian: token
per model, hari dan tugas"), `StatusLine.svelte` ("token hari ini: 128,5 rb", opens the page).

New `Usage.svelte`:

1. Period: **Hari ini**, **7 hari** (default), **30 hari**, **Semua**; remembered in
   `localStorage`.
2. Summary: total tokens, runs, and cost with how many runs it covers.
3. Tokens per day, by CLI (not for Hari ini). Empty days show as empty, not skipped.
4. Per model: model and CLI, login, run, input baru, cache dibaca, cache ditulis, output,
   total, biaya. A missing model name reads "model tidak dilaporkan".
5. Tugas terbesar: goal, folder, CLI and model, total. A click opens the task when its
   folder is in the list.
6. Notes: where the numbers come from; how many runs reported nothing; that USD is each
   CLI's estimate and not a bill; that the Terminal tab is not counted.

States: loading, error (the command's message), and empty ("Belum ada tugas pekerja di
rentang ini"). Reload when a task ends. Numbers use `id-ID`; the status line uses compact
notation.

### T7 look and behaviour

Reading this as: a tool page for the developer who pays for the tokens, in Mandor's own dark
window style (`app.css`), dial ENERGY 1 / RHYTHM 2 / MOTION 1. The question it answers: which
model, day and task used the tokens? Focal point: the total. No cards, icons, gradients or
animation; sections are a heading and their content, 28px apart, at most 1100px wide.

- **Colours**: text and lines from `app.css`; one new token `--data: #338ced` for every bar
  (3:1 on `--bg`, not the accent or a status colour). The accent marks only the chosen
  period. Bars are not coloured per CLI: five hues in one stack fail the colour-blind check
  as soon as a CLI is missing, so each CLI gets its own named row instead.
- **Period**: four buttons in one `role="group"` ("Rentang waktu") with `aria-pressed`, at the
  top left; they scope everything below. While reloading, the old numbers stay at 60%
  opacity. An answer that arrives after a newer request is dropped.
- **Summary**: the total at 32px semibold in full digits with the label "token"; below it one
  muted line: `12 run · US$0,42 menurut perkiraan CLI (9 dari 12 run)`. Without any cost:
  `12 run · biaya tidak dilaporkan`. Without any tokens the total is "-".
- **Token per hari** (not for Hari ini): one row per line of data: name on the left (150px),
  columns in the middle, the row's total on the right. First "Semua CLI" (columns 72px high),
  then, only when two or more CLIs ran, one row per CLI (36px high, `ALL_CLIS` order; API key
  and subscription together). All rows share one scale (tokens per pixel), set by the largest
  column of "Semua CLI" at 72px, so a CLI's column can be compared with the total above it; a
  CLI row grows past 36px when its own largest column needs it. One date axis below them:
  first, middle and last date. Columns are HTML/CSS: at most 24px wide, 2px gap, top corners
  3px, square on a 1px `--line` baseline, at least 2px high when the value is above zero,
  nothing at zero.
- **Long periods**: one column per day up to 62 days, else per 7 days, else (over 434 days)
  per 28 days, counted back from today; the heading then reads "Token per minggu" or "Token
  per 4 minggu". Semua starts at the first day with a run. Do date arithmetic in UTC on the
  `YYYY-MM-DD` strings, so summer time cannot skip a day.
- **Hover**: the whole column slot is the target. One tooltip with the date (or date range),
  the total and each CLI with tokens, value first; it stays inside the page. Each row of
  columns is `role="img"` with a label that says its name, total and largest day. A
  `<details>` "Lihat angkanya" below holds the same data as a table (date, run, total, each
  CLI), newest first, without empty dates; that is the keyboard and screen reader route.
- **Tables**: `table.grid` with right-aligned `tabular-nums` numbers, inside an
  `overflow-x: auto` box so the page itself never scrolls sideways. Model table: the model in
  bold, CLI and login muted below it, then the number columns; headings may wrap. Unknown is
  "-", never 0. Cost: `Intl.NumberFormat("id-ID", USD, 2 to 4 decimals)`. Hide the cost
  column when nothing in it was reported.
- **Tugas terbesar**: goal (one line, cut with an ellipsis, full text in `title`), below it
  muted folder name, CLI, models and date; the total on the right. The goal is a `<button>`
  only when `store.allEntries` has the task id (then `store.selectTask` with that folder);
  otherwise plain text. Label a list of 20: "20 tugas terbesar".
- **Notes** at the bottom, muted, a plain list:
  - "Angka berasal dari laporan tiap CLI di akhir tugas. Hari mengikuti jam komputer ini."
  - "{n} dari {runs} run tidak melaporkan token, jadi tidak ikut dihitung." (only when n > 0)
  - "Biaya adalah perkiraan dari CLI, bukan tagihan. Di mode Langganan, itu bukan uang yang kamu bayar." (only when a cost is shown)
  - "Percakapan di tab Terminal tidak tercatat di sini."
- **States**: first load "Memuat pemakaian…"; error: the message in `.bad` plus a button
  "Coba lagi"; empty: "Belum ada tugas pekerja di rentang ini." plus, unless Semua is chosen,
  a button "Lihat semua waktu", and in Semua "Kirim tugas dari percakapan; pemakaiannya
  muncul di sini setelah tugas selesai."
- **Reload**: the store keeps `usageToday` (total of today, or null) and a counter
  `usageTick`. Both change when a followed task goes to `done`, and every 5 minutes, because
  `mandor run` and `mandor mcp` also write runs this window gets no event for. The page
  reloads when `usageTick` changes.
- **Status line**: a borderless `<button>` that looks like the text beside it, "token hari
  ini: 128,5 rb" (compact `id-ID`), title "Buka halaman Pemakaian". Hidden while `usageToday`
  is null.
- `WorkersPanel.svelte` says today's tokens are on the Pekerja page, which does not show
  them: change it to name Pekerja for CLI and login mode, and Pemakaian for tokens.
- Copy rules: no em dash, no emoji, no arrows on buttons.

Check on screen, not only in code: four items in the 260 px sidebar must fit ("Pengaturan"
is close to the limit at 11 px); the page at 900 px wide with the sidebar open; keyboard
focus on the period buttons.

Verify: `npm run check` and `npm run build` in `app`.

## T8. Docs (`README.md`, `CHANGELOG.md`)

- README: Status "Next" row, `mandor usage` in Other commands, Pemakaian in the desktop
  app section, `/usage` in the command list, the v0.5 roadmap row, "tokens today" as a local day.
- CHANGELOG, Unreleased. Added: the page, `/usage`, `mandor usage`, tokens in the status
  line, `usage_by_model` in `result.json`. Changed: "today" is the computer's own day, not
  UTC. Fixed: a Claude Code run's tokens now include its subagents.

## Order and size

T1, T2, T3, T4, T5, T6, T7, T8, one after another. T1 to T6 and T8 fit `haiku-coder`; T7 touches
eight files and goes to `sonnet-dev`. T2 and T4 carry the most risk (counting).

## Final checks

```sh
cargo fmt --all --check
cargo clippy --workspace --exclude mandor-dev --all-targets --locked -- -D warnings
cargo test --workspace --exclude mandor-dev --locked
cd app && npm ci && npm run check && npm run build && cd ..
cargo clippy -p mandor-dev --all-targets --locked -- -D warnings
cargo test -p mandor-dev --locked
```

Then open the app on a temporary `MANDOR_DATA_DIR` filled by fake CLI runs (never the real
data folder) and look at the page in all four periods, empty and filled.

## Risks

- `'localtime'` depends on the system's time zone data. If SQLite cannot convert, `date()`
  gives NULL and rows would vanish: the tests above catch it on all three systems.
- Old rows have one row per run and, for Claude Code, no subagent tokens. They stay as they
  are; the CHANGELOG says the fix applies to new runs.
- The agy split comes from a synthetic fixture. The adapter is experimental; recheck it with
  the first real recording.

## Assumptions (tell the user)

- The next step was taken from the README roadmap (v0.5); the user did not name a feature.
- Default period 7 days; days follow the computer's time zone.
