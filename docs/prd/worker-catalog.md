# PRD: Worker catalog and automatic choice (v0.5, part 2)

Status: design reviewed, no code written. Branch `feat/worker-catalog`, from `713e457`
(`feat/usage-per-model`).

## Goal

The user keeps a list of workers with a price tier. When nobody names a worker, Mandor picks
the cheapest one that is ready, allowed and set up for the kind of task.

- `mandor run "Explain how auth works"` runs without `--cli`; `--cli auto` is the same.
- `mandor_delegate` and `mandor_fanout` take `worker: "auto"`, which is also the default.
- `config.toml` holds the catalog. Without the file a built-in catalog is used.
- `mandor config check` shows the catalog in use and where each value comes from.
- A catalog price turns the tokens of a run without a reported cost (Codex) into USD.

Design: "Routing dan biaya" and "Konfigurasi" in the user's CLI design document.

## Non-goals (next parts of v0.5)

- Escalation ladder: no retry and no second worker after a failure. One run per task stays.
- `budget_usd`, and moving a task when a worker hits a rate limit or is busy.
- The window: no "auto" in the composer or in a Tim, no catalog editor. Tasks that
  `mandor mcp` forwards to the app can use `auto`, because the MCP server code is the same.
- Other `config.toml` settings (parallel limits, time limits) and the project file.
- No `state.db` change (`SCHEMA_VERSION` stays 1) and no new MCP tool.

## Decisions

1. **An explicit worker always wins.** `--cli codex` or `worker: "codex"` never looks at the
   catalog, except for the price of a run (decision 8). With `auto`, model and login come from
   the catalog, so `--model`/`--auth` (`model`/`auth` in MCP) with `auto` is a usage error.
2. **Rules, not a model.** The choice costs no tokens:
   1. Keep workers whose `good_at` has the kind, whose tier is at least the kind's lowest tier
      (explore, test, edit: 1; review, research: 2), and that are ready.
   2. Leave out workers that keep failing: 5 or more finished tasks of this kind and less than
      half of them passed (pass step below 5). When that leaves nobody, skip this rule.
   3. Keep only the lowest tier that is left. So a cheap worker that keeps failing (an expired
      key looks like that too) moves the task up a tier instead of failing for ever.
   4. Best pass rate for this kind first, in steps of 10 points, so that small differences do
      not beat price. A worker with fewer than 5 finished tasks of the kind counts as 100%:
      it is not judged yet.
   5. Among the workers that are still equal, a subscription login first (no cost per task).
      Then, only when *every* worker still equal has a known cost, the lowest average cost per
      task. One unknown cost means costs are not compared at all: otherwise an expensive worker
      with a known cost would beat a cheap one that reports none.
   6. Then the order in the catalog.

   The history covers the last 14 days, so a worker that was repaired comes back by itself.
3. **Terms of service above cost.** "Ready" includes `policy::check`. The policy table stays in
   the binary; `config.toml` cannot loosen it. A catalog entry with a login the table never
   allows (Claude Code with a subscription) is a config error. `auth = "subscription"` written
   by the user in `config.toml` is the opt-in the table asks for. The built-in catalog has only
   `api_key` workers.
4. **Nobody ready means an error, not a doubtful choice.** New `ErrorKind::NoWorker`
   (`no_worker`, exit code 4) names every worker of the catalog and why it was left out. No
   task is recorded, because there is no worker to record.
5. **Ready is checked the way a run checks it**: policy, experimental switch, program on PATH,
   then `Adapter::build` with a probe spec. `build` does no IO and returns the exact
   `auth_missing` or model message, for example for the one key an OpenCode model needs.
   A subscription login cannot be checked, because Mandor never reads it.
6. **A broken `config.toml` is never replaced by the built-in catalog.** `auto` then fails with
   the file, line and reason (`config`, exit code 2). A run with an explicit worker still works.
7. **`[[workers]]` in the file replaces the whole built-in list.** What the file shows is what
   Mandor uses. `[router.min_tier]` changes single kinds.
8. **Prices come only from the user.** Mandor ships no price list: it would go stale and give
   wrong numbers. A reported cost always wins over a catalog price. Tokens read from the cache
   cost `cached_input`, or the `input` price when that is missing (an upper bound). Tokens
   written to the cache cost the `input` price, which is too low where a provider charges more.
9. **Location.** `config.toml` is in the OS config folder
   (`ProjectDirs::from("dev", "kele", "mandor").config_dir()`; on Windows
   `%APPDATA%\kele\mandor\config\config.toml`). When `MANDOR_DATA_DIR` is set, it is in that
   folder, so a portable setup stays in one place and tests never read the developer's file.

Built-in catalog, in this order (Claude Code's own aliases; Codex uses its default model):

| id | cli | model | tier | auth | good_at |
| --- | --- | --- | --- | --- | --- |
| `claude-haiku` | claude | `haiku` | 1 | api_key | explore, test, edit |
| `claude-sonnet` | claude | `sonnet` | 2 | api_key | all five |
| `codex` | codex | none | 2 | api_key | all five |
| `claude-opus` | claude | `opus` | 3 | api_key | all five |

## The file

```toml
# Optional: the lowest tier per kind of task.
[router.min_tier]
review = 1

[[workers]]
id = "codex-chatgpt"
cli = "codex"
tier = 1                     # 1 cheap, 2 middle, 3 expensive
auth = "subscription"        # default: api_key
good_at = ["explore", "edit", "test"]

[[workers]]
id = "codex-api"
cli = "codex"
model = "gpt-5"
tier = 2
good_at = ["review", "research"]
price = { input = 1.25, output = 10.0, cached_input = 0.125 }   # USD per 1M tokens
```

## Rules for every task

- Edition 2024, MSRV 1.89 for the CLI crates (nothing newer), 1.92 for the app.
- Clippy runs with `-D warnings`; the workspace warns on `unwrap_used`, `todo`, `dbg_macro` and
  missing `Debug`. `expect` is fine in tests only.
- Doc comments and command-line text in English, window text in Indonesian; match the code
  around it. No em dashes.
- Do not weaken or delete an existing test. The tests listed here are part of the task.
- Tasks run one after another in one checkout. Each ends with its own check command.
- A test about "the last 14 days" must not depend on today's date: insert rows with
  `created_unix` computed from the current time.

## T1. Catalog (`Cargo.toml`, `crates/mandor-core/{Cargo.toml, src/catalog.rs (new), src/lib.rs, src/spec.rs, src/error.rs}`)

Workspace dependency `toml = { version = "1", default-features = false, features = ["std", "serde", "parse"] }`,
used by `mandor-core`. `Cargo.lock` changes with it.

`spec.rs`: `impl TaskKind { pub const ALL: [TaskKind; 5] }` in the order Explore, Test, Edit,
Review, Research.

`error.rs`: `ErrorKind::NoWorker` ("No worker of the catalog can take the task."): exit code 4,
`RunStatus::Unavailable`, `"no_worker"`, added to `ALL` (23) and to the exit code test. Also:

```rust
/// Whether a task that ended this way says something about the worker's work. Problems of the
/// setup, the user's input or Mandor itself do not.
pub const fn counts_against_worker(self) -> bool
```

True for WorkerError, WorkerExit, EmptyOutput, WorkerBlocked, AcceptFailed, OutOfScope,
TimeoutTotal, TimeoutIdle; false for the others (write the match without `_`).

`catalog.rs` (pure, no IO):

```rust
pub const CONFIG_FILE: &str = "config.toml";
pub const MAX_WORKERS: usize = 32;

/// USD per one million tokens.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Price { pub input: f64, pub output: f64, /* skip when None */ pub cached_input: Option<f64> }
impl Price {
    /// `None` unless the run reported both input and output.
    pub fn cost(&self, tokens: &TokenSplit) -> Option<f64>
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CatalogWorker {
    pub id: String, pub cli: CliId, pub model: Option<String>, pub tier: u8,
    pub auth: AuthMode /* default ApiKey */, pub good_at: Vec<TaskKind>, pub price: Option<Price>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)] #[serde(rename_all = "snake_case")]
pub enum ValueSource { BuiltIn, ConfigFile }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct KindTier { pub kind: TaskKind, pub tier: u8, pub source: ValueSource }

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Catalog { pub workers: Vec<CatalogWorker>, pub workers_source: ValueSource, pub min_tiers: Vec<KindTier> }
impl Catalog {
    pub fn built_in() -> Self;
    /// Reads the text of `config.toml`. An empty text is the built-in catalog.
    pub fn parse(text: &str) -> Result<Self, MandorError>;   // ErrorKind::Config
    pub fn min_tier(&self, kind: TaskKind) -> u8;
    /// Kinds that no worker of the catalog may take, whatever is installed.
    pub fn uncovered(&self) -> Vec<TaskKind>;
}
```

- Cost: `((input + cache_write) * input_price + cache_read * cached_input.unwrap_or(input_price)
  + output * output_price) / 1e6`, missing cache counts as 0.
- `parse` strips a leading UTF-8 BOM, refuses unknown fields everywhere, and gives one-line
  messages. A TOML error: `line 4: <the toml message on one line>` (line from the error's span).
  A checked rule: `worker "x": <reason>`.
- Checked rules: `id` is 1 to 40 characters of `a-z 0-9 - _` and unique; `tier` and every
  `min_tier` is 1, 2 or 3; `good_at` is not empty and has no kind twice; `edit` and `test` only
  for claude and codex; `model` passes `spec::validate_model`, and opencode and omp need
  `provider/model`; the login is one `policy_for(cli)` can ever allow (`api_key` false for agy,
  `SubscriptionRule::Denied` for claude, opencode, omp); two workers may not have the same cli,
  model and login (their history could not be told apart); a price is finite, not negative, and
  only for `api_key`; at least 1 and at most `MAX_WORKERS` workers when `workers` is there.

Tests: built-in catalog (ids, tiers, all `api_key`, passes its own checks, `uncovered` empty);
the file above, with sources; an empty text and a BOM; one bad file per rule, checking that the
message names the worker or line; cost with and without `cached_input`
(input 800,000, cache read 200,000, output 100,000 at 1 / 10 / 0.1 USD: 1.82; without
`cached_input`: 2.0), and `None` without output.

Check: `cargo test -p mandor-core && cargo clippy -p mandor-core --all-targets -- -D warnings`.

## T2. The choice (`crates/mandor-core/src/{router.rs (new), lib.rs}`)

```rust
/// Fewer finished tasks of a kind than this: the worker is not judged yet.
pub const JUDGED_AFTER: u64 = 5;
/// How far back the history goes.
pub const HISTORY_DAYS: i64 = 14;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct History { pub passed: u64, pub failed: u64, /* average per task */ pub cost_usd: Option<f64> }

#[derive(Debug, Clone)]
pub struct Candidate<'a> { pub worker: &'a CatalogWorker, /* why it cannot run now */ pub blocked: Option<String>, pub history: History }

/// Why `auto` took a worker. Stored in `result.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Route { pub worker: String, pub tier: u8, pub reason: String }

/// The index of the chosen candidate. Candidates are in catalog order.
pub fn choose(kind: TaskKind, min_tier: u8, candidates: &[Candidate<'_>]) -> Result<(usize, Route), MandorError>
```

- Pass rate step: 10 when `passed + failed < JUDGED_AFTER`, else
  `(passed * 20 + n) / (2 * n)` with `n = passed + failed` (9 of 10 is 9, 19 of 20 is 10).
- A worker is left out by rule 2 when it is judged and its pass step is below 5.
- Do not write rules 4 to 6 as one comparator: comparing costs pairwise and skipping unknown
  ones is not transitive. Narrow the list step by step: best pass step; then subscription
  workers if there are any; then, if all costs are known, the lowest (`f64::total_cmp`); then
  the first.
- `reason`: `tier 1, no explore tasks in the last 14 days` or
  `tier 1, passed 9 of 10 explore tasks in the last 14 days, about $0.0200 per task` (cost part
  only when known and the login is `api_key`). When rule 2 left workers out, add
  `; left out claude-haiku (passed 0 of 5)`, names in catalog order.
- Error (`NoWorker`), one line: `no worker in the catalog can take a review task: claude-haiku
  is not set up for it (good_at); cheap is tier 1, below the lowest tier for review (2);
  codex: <blocked>. Change the catalog in config.toml or name a worker`. Per worker the first
  reason in the order good_at, tier, blocked.

Tests: each rule of decision 2 alone: kind; lowest tier; a blocked worker in the lowest tier
moves up a tier; 4 failures of 4 are not judged; a tier 1 worker with 5 failures of 5 moves the
task to tier 2 and the reason says so; when every worker keeps failing one is still chosen; 95%
and 100% tie, so the cheaper wins; a subscription before a known cost; one unknown cost among
equals means catalog order, also when a later worker has a known cost. Both reason forms, and
the error text with all three reasons.

Check: as T1.

## T3. History (`crates/mandor-store/src/lib.rs`)

```rust
/// How the finished tasks of one kind went for one CLI, model and login.
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryRow {
    pub cli: String, pub model: Option<String>, pub auth_mode: String,
    pub passed: u64, pub failed: u64,
    /// Sum over the tasks whose cost is known, and how many those are.
    pub cost_usd: Option<f64>, pub cost_tasks: u64,
}
pub fn worker_history(&self, kind: TaskKind, since_unix: i64) -> Result<Vec<HistoryRow>>
```

First, `finish` stops filling `tasks.model` with the reported model (`model = COALESCE(model,
?11)` goes away): the column then always holds the *requested* model, or NULL for the CLI's
default. Without this a run of the default model cannot be told from a run that named the same
model. The reported name stays in `usage.model` and `result.json`; no code outside tests reads
`TaskRow.model`. This is the one allowed change to an existing assertion: in `task_life_cycle`,
`row.model` is now `None` instead of `gpt-x`, with a comment that says why.

One query over `tasks` (kind, `created_unix >= since`), passed = status `ok`, failed = status
`failed` or `timeout` with an `error_kind` for which `ErrorKind::counts_against_worker()` is
true (build the `IN` list from `ErrorKind::ALL`; the names are constants). Other tasks are left
out. The cost of a task is the sum of its `usage` rows, unknown when any row has no cost
(`LEFT JOIN` on a grouped subquery). Group by cli, model, auth_mode, in that order.

Tests: passed, failed, timeout, cancelled, `setup_failed`, orphaned and running tasks; another
kind; a task before `since`; cost with two usage rows, one of them unknown; a requested and a
default model in separate rows although both report the same model.

Check: `cargo test -p mandor-store && cargo clippy -p mandor-store --all-targets -- -D warnings`.

## T4a. The `route` field (`crates/mandor-core/src/result.rs`, `crates/mandor-runner/src/lib.rs`, and the places that build the structs)

Only the field and its way from the request to the result; nothing sets it yet.

- `WorkerResult.route: Option<Route>` (`#[serde(default, skip_serializing_if = "Option::is_none")]`,
  "Why `auto` took this worker; `None` when the caller named it."). `TaskRequest.route:
  Option<Route>`; `Task` keeps it (like `setup`) and `build_result` copies it. `TaskSpec` does
  not change. Add `route: None` everywhere else these two are built: `mandor-cli/src/run.rs`,
  `mandor-mcp/src/lib.rs` (2), `mandor-runner/src/{lib.rs, usage.rs}` tests,
  `mandor-store/src/lib.rs` tests, `mandor-testkit/tests/observe.rs` (3),
  `app/src-tauri/src/{engine.rs, notify.rs, rules.rs}`.

Check: `cargo check --workspace --all-targets && cargo test -p mandor-runner`.

## T4b. Config file and choice (`crates/mandor-runner/src/{route.rs (new), lib.rs}`)


```rust
/// A worker chosen by [`Runner::route`].
#[derive(Debug, Clone)]
pub struct Routed { pub cli: CliId, pub model: Option<String>, pub auth: AuthMode, pub route: Route }

impl Runner {
    /// Where `config.toml` is, whether it exists or not.
    pub fn config_path(&self) -> Option<PathBuf>;
    /// The catalog in use. Read on every call, so an edit counts without a restart.
    pub fn catalog(&self) -> Result<Catalog, MandorError>;
    /// Picks the worker for a task that names none. Reads files and `state.db`: call it from a
    /// blocking thread.
    pub fn route(&self, kind: TaskKind, allow_experimental: bool) -> Result<Routed, MandorError>;
    /// Why `worker` cannot run a task of `kind` now; `None` when it is ready.
    pub(crate) fn blocked(&self, worker: &CatalogWorker, kind: TaskKind, allow_experimental: bool) -> Option<String>;
}
```

- `config_path`: decision 9 (`DATA_DIR_VAR` through `host.non_empty`).
- `catalog`: a missing file is `Catalog::built_in()`; any other read error, text that is not
    UTF-8, and a parse error are `ErrorKind::Config` with `<path>: <reason>`.
- `route` inside a worker returns the same `Recursion` error as `run_worker`; share the
    message.
- `blocked`: decision 5, first problem wins. Reuse the policy context of
    `run_worker` and `workers_report` (one helper), and the experimental message.
- History: `worker_history` since `now - HISTORY_DAYS`. A row belongs to the catalog worker with
  the same cli, login and model, where no model equals only no model; every other row belongs to
  nobody. Without a store the history is empty.

Tests in `route.rs` (temporary data folder, no programs needed): config path with
`MANDOR_DATA_DIR`; missing, broken and non-UTF-8 file; a valid file; history rows go to the
right worker (exact model, no model, a model nobody lists goes to nobody); recursion; the error
of `route` names a program that is not on PATH.

Check: `cargo test -p mandor-runner && cargo clippy -p mandor-runner --all-targets -- -D warnings`.

## T4c. Price and report (`crates/mandor-runner/src/{route.rs, lib.rs, workers.rs}`)

- Price (`execute_observed`, right after `build_result`, before `safe::finish`): when the login
  is `api_key`, `usage.cost_usd` is `None`, `usage_by_model` is empty, and the catalog has a
  worker with this cli, `api_key` and exactly the *requested* model (`spec.model`), with a
  price: set `cost_usd` from `Price::cost(&TokenSplit::of(cli, &usage))` and `cost_source =
  Catalog`. When the catalog cannot be read and tokens were reported, add the warning
  `no price used: <config error>` instead. The run itself never fails because of this.
- `workers.rs`: `WorkersReport.catalog: CatalogInfo { source: ValueSource, path: Option<String>,
  error: Option<String>, workers: Vec<CatalogEntry> }`, `CatalogEntry { #[serde(flatten)] worker:
  CatalogWorker, ready: bool, reason: Option<String> }`. With a config error the list is empty
  and `source` is `ConfigFile`. `ready` uses `blocked` with the first kind of `good_at` and
  `allow_experimental = false`.

Tests: price set; not set for a subscription, a reported cost, or another model; the warning; the
report with the built-in catalog and with a broken file.

Check: as T4b.

## T5. Command line (`crates/mandor-cli/src/{lib.rs, run.rs, config.rs (new), tasks.rs, usage.rs}`)

- `--cli`: value `auto` (first), `default_value = "auto"`. Help: "Worker CLI. auto picks the
  cheapest worker of the catalog that is ready and fits the kind (see `mandor config check`)."
  `--auth` becomes optional (`Option<AuthArg>`, help says the default is `api_key`).
- `From<CliArg> for CliId` cannot cover `auto`: replace it with `fn cli(self) -> Option<CliId>`,
  `None` for auto.
- `auto` with `--model` or `--auth`: `mandor: error [usage]: --model and --auth need --cli; with
  auto they come from the catalog`, exit code 2.
- After the choice, on stderr: `mandor: auto chose codex-api (codex, gpt-5, api_key): tier 2,
  no review tasks in the last 14 days` (`default model` when it has none). The choice comes
  after the goal is read. A route error is printed like the goal error and returns its exit code.
- `mandor config check [--json]` in `config.rs` (`Command::Config`, subcommand `Check`):

```text
Config file: C:\...\config.toml (not found, so the built-in values are used)

Workers (built in):
ID             TIER  CLI     MODEL    LOGIN    GOOD AT                                PRICE
claude-haiku      1  claude  haiku    api_key  explore, test, edit                    -
codex             2  codex   default  api_key  explore, test, edit, review, research  -

Lowest tier per kind: explore 1, test 1, edit 1, review 2, research 2 (all built in)
```

  With a file: `Config file: <path>`, `Workers (config.toml):`, and values from the file marked
  in the tier line: `review 1 (config.toml)`; the "(all built in)" part only when it is true.
  A price shows as `$1.25 in, $10 out, $0.125 cached`. For each kind in `uncovered()`: `No
  worker can take a review task.` An invalid file: `mandor: error [config]: ...` on stderr, exit
  code 2. JSON: `{ schema: "mandor.config/v0", path, found, workers_source, workers, min_tiers,
  uncovered }`. Reuse the column helper `aligned` of `usage.rs` when it fits.
- `mandor workers`: after the CLIs, `Catalog for auto (built in):` or `(<path>)` and one line per
  worker: `  claude-haiku: tier 1, explore, test, edit: ready` or `: not ready (<reason>)`; a
  config error as `Catalog for auto: <error>`.
- `usage.rs`: both notes now say `each CLI's own estimate, or the price in config.toml, not a
  bill`; update the expected text of the existing test.

Unit tests: the render function of `config check` for the built-in catalog and for the file
above.

Check: `cargo test -p mandor-cli && cargo clippy -p mandor-cli --all-targets -- -D warnings`.

## T6. MCP (`crates/mandor-mcp/src/lib.rs`, `crates/mandor-testkit/tests/mcp.rs`)

- `WorkerInput::Auto`; `DelegateInput.worker: Option<WorkerInput>`, `#[serde(default)]`: "Which
  CLI does the task. auto (the default) picks the cheapest worker of the user's catalog that is
  ready and fits the kind; model and auth then come from the catalog."
- `From<WorkerInput> for CliId` becomes `fn cli(self) -> Option<CliId>`, `None` for auto.
- `request_from` returns `Result<TaskRequest, MandorError>`: its own checks are `Usage`, and the
  kind of a routing error (`no_worker`, `config`, `recursion`) reaches the caller in
  `error.kind` (today `input_error` always writes `usage`; other callers keep it).
- `request_from` checks the whole input first, then routes when the worker is `auto` or missing.
  It may read files now, so `mandor_delegate` and `mandor_fanout` call it in `spawn_blocking`.
  `model` or `auth` with auto: `model and auth need a named worker; with auto they come from the
  catalog`. Add the route to `ResultView` (like `write`, skipped when `None`), and in
  `task_text`, `Task <id> on codex (auto: codex-api, tier 2, no review tasks ...) ended: ok.`
- `INSTRUCTIONS`: one sentence: leave `worker` out unless the user names a CLI or the task needs
  one. `mandor_workers` text: a line `Catalog for auto: claude-haiku ready, codex not ready`, or
  the config error.
- Tests: a delegate without `worker` runs the catalog's worker and shows the route; `auto` with
  `model` is a tool error; `auto` without any installed CLI has `error.kind` `no_worker`, and with
  `MANDOR_DEPTH=1` `recursion`; a fan-out with two `auto` tasks; `mandor_workers` has the catalog.
  In `bad_input_is_a_tool_error` the assertion on `auto` stays true (no worker is installed);
  only its comment changes.

Check: `cargo test -p mandor-mcp -p mandor-testkit --test mcp && cargo clippy -p mandor-mcp -p
mandor-testkit --all-targets -- -D warnings`.

## T7. End to end (`crates/mandor-testkit/tests/e2e.rs`)

With the fake CLIs (`Env::install`, `record`), and `config.toml` written into the data folder:

1. No `--cli`, no config, `ANTHROPIC_API_KEY`, claude installed: explore runs `--model haiku`;
   stderr has `auto chose claude-haiku`; `result.json` has `route.worker`.
2. `--kind review` with only codex and its key: the built-in `codex` worker.
3. A subscription worker in tier 1 runs without any key.
4. Broken `config.toml`: no `--cli` is exit code 2 and names the file; `--cli codex` still runs.
5. Nothing installed: exit code 4, stderr names every built-in worker, no run folder is made.
6. `--cli auto --model x` is exit code 2.
7. Two tier 1 workers, the first one's CLI fails (exit code 1): five runs take the first, the
   sixth takes the second. The same with the second worker in tier 2.
8. A price for codex: `read_only_ok.jsonl` (input 18,200 of which 12,000 cached, output 640) at
   1.25 / 10 / 0.125 costs 0.01565, `cost_source` is `catalog`, and `mandor usage --json --since
   all` has the same cost.
9. `mandor config check` and `--json`, without and with a file; `mandor workers` lists the catalog.

Check: `cargo test -p mandor-testkit --test e2e`.

## T8. Texts (`README.md`, `CHANGELOG.md`, `app/src/lib/Usage.svelte`)

- README: a section "Worker catalog" after "Other commands" (file location per OS and with
  `MANDOR_DATA_DIR`, the example file, the built-in table, the rules of decision 2 in plain
  words, prices); flags `--cli` and `--auth`; `mandor config check` in the command table; an
  example without `--cli`; the MCP table and its `worker` default; exit code 4 with `no_worker`,
  and that no `result.json` is printed then; README:529 ("`api_key` unless you pass `--auth
  subscription`": a catalog worker with `auth = "subscription"` is an opt-in too); status and roadmap (catalog and automatic choice
  done, unreleased; ladder and budgets to come).
- CHANGELOG, Unreleased: Added (catalog, auto, config check, prices, `route` in `result.json`),
  Changed (`--cli` is no longer required; `worker` is optional in MCP).
- `Usage.svelte:194` "menurut perkiraan CLI" becomes "perkiraan" and the note on line 339
  becomes "Biaya adalah perkiraan CLI, atau token dikali harga di config.toml. Ini bukan tagihan.
  Di mode Langganan, itu bukan uang yang kamu bayar."

## Order

One after another: T1, T2, T3, T4a, T4b, T4c, T5, T6, T7. T8 touches no Rust and may run beside
any of them.

## Checks at the end

`cargo fmt --all --check`; `cargo clippy --workspace --all-targets -- -D warnings`;
`cargo test --workspace`; in `app`: `npm run check` and `npm run build`; by hand: `mandor config
check`, `mandor workers` and a run without `--cli` on a temporary `MANDOR_DATA_DIR`.

## Risks

- A model alias that a CLI drops later: the run fails with the CLI's own message; the user can
  change the catalog without a new Mandor.
- `tasks.model` of runs recorded before this change may hold a reported name, so for the first 14
  days a row can go to the wrong worker or to nobody.
- `mandor mcp` with this part and a running app without it would refuse calls that leave `worker`
  out. Forwarding is not in any release yet (v0.4.0 has none), so ship both in one release.
- Quota and key errors count as failures, because the CLIs report them as ordinary failures.
- `auto` keeps the first worker of a tier until it fails or a cheaper one has known costs, so a
  second worker of the same tier may never be tried. Accepted for now.
- An `auto` task may pick a subscription worker that is busy. It waits in the MCP server, and in
  `mandor run` it ends with `subscription_busy`. The ladder will handle it.

## Assumptions the user may want to change

- The built-in tiers, and that review and research start at tier 2.
- `auto` as the default of `mandor run` and of the MCP tools.
- No built-in prices.
- A subscription counts as free when workers of one tier are compared.
