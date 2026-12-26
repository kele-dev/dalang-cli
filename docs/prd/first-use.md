# First use without confusion

## Goal

A new user goes from the first start to a first task without a dead end and without knowing
Mandor's terms: open the app, choose a folder, accept a suggested team, click an example, press
Enter. What is missing (a CLI, a login, an API key) is said before a task fails, next to the
button that fixes it.

## Non-goals

- No change in Rust, in the ToS rules, in how a receiver is chosen (decision 11) or in what a
  task may write.
- Mandor installs no CLI and logs in to nothing for the user.
- No tour, no tooltips that pop up, no new dependency.

## Decisions

1. The order is folder, then team, then task. The first-run window only welcomes, shows what is
   ready and opens the folder picker. The team is suggested in the folder's conversation.
2. The suggested team is the template that needs the least extra setup on this computer.
3. A login with a subscription stays opt-in: the suggestion uses the template as it is (API key),
   and a button offers "Use my Codex login" where the rules allow it. Mandor never switches by
   itself.
4. A folder opened with the picker gets the team by itself only when there is exactly one team.
5. An example only fills the message box. The user sends it.
6. The question about `mandor.json` waits until the folder has a team, so that there is one
   question at a time.

## Task 1: readiness (`app/src/lib/ready.ts`, `app/tests/ready.test.mjs`)

Pure functions, no Svelte, only type imports from `./api` (so that node can test them).

```ts
export type Need = "ready" | "install" | "login" | "mode";
export interface AgentState { need: Need; /** Rust's explanation of the login mode, in the window's language. */ text: string | null }
/** null while nothing is known yet. */
export function agentState(a: AgentSpec, d: Detection | null, isMain?: boolean): AgentState | null;
export function bestTemplate(templates: Template[], d: Detection | null): Template | null;
/** Whether helper `index` may be offered the user's own Codex login instead of an API key. */
export function canUseLogin(team: Team, index: number, d: Detection | null): boolean;
```

- `agentState`: no worker of that CLI in `d.report.workers`, or not `installed` -> `install`. For a
  subscription with `saved_login === false` -> `login`. For the main agent on a subscription
  nothing else counts (the refusal in `modes` is about helpers) -> `ready`. Otherwise the CLI's
  entry in `d.clis[].modes` for that login: not usable -> `mode`, else `ready`; `text` is its text.
- `bestTemplate`: sum over main and helpers of install 3, login 1, mode 1, ready 0; the lowest sum
  wins, the first one of equals. `d === null` -> the first template. No templates -> null.
- `canUseLogin`: helper is Codex with `api_key`, its state is `mode`, Codex has
  `saved_login === true`, the Codex subscription mode is usable, and no agent of the team (main
  included) is on a Codex subscription.

Tests: each `need`; main Claude subscription is ready although its mode is refused for helpers;
unknown (`null`) `saved_login` is not `login`; `bestTemplate` prefers codex-claude when only Codex
is signed in and Claude Code is installed without a login; ties keep the order; `canUseLogin` true once, false when
the main agent or another helper is on the Codex subscription, false without a saved login.

## Task 2: store (`app/src/lib/store.svelte.ts`)

- `detection: Detection | null`, `detecting: boolean`, `detectError: string | null` (`$state`), and
  `async detect()`: sets them; the old detection stays visible while a new one loads; an older
  answer never replaces a newer one (counter, as in `loadUsageToday`).
- `setTeam(teamId, path = this.current)`.
- `async adoptTeam(team: Team)`: remembers the open folder, `api.saveTeam`, `loadTeams`, then
  `setTeam(saved.id, folder)`.
- `openFolder`: after `loadProjects`, when the opened project has no team and there is exactly one
  team, `setTeam` for it, before `selectProject`.
- `Workers.svelte` and `FirstRun.svelte` use the store's detection instead of their own.

## Task 3: the pieces in the conversation

`app/src/lib/AgentRows.svelte`, props `{ team: Team; onUseLogin?: (index: number) => void }`. One
row per agent, main first: a state sign, the role (`Main agent` or `roleLabel`), `CLI_NAMES` and
`authLabel`, and a sentence:

| State | English | Indonesian | Action |
| --- | --- | --- | --- |
| null | Checking… | Memeriksa… | |
| ready | Ready | Siap | |
| install | Not installed. In a terminal, run `npm install -g @openai/codex` (Claude Code: `@anthropic-ai/claude-code`; other CLIs: no command) | Belum terpasang. Di terminal, jalankan … | |
| login | Not signed in. In a terminal, run `codex` or `claude` and sign in | Belum login. Di terminal, jalankan … lalu login | |
| mode | the text from Rust | the same | `Open Settings` for an API key; `Use my Codex login` when `onUseLogin` is given and `canUseLogin` |

When a helper is on a subscription, its text from Rust shows too when it is ready (the opt-in
terms). The state is never color alone: a sign (`✓` or `!`) with the words. Under the rows, when
something is missing: `Check again` (calls `store.detect()`, disabled while `detecting`), and
`store.detectError` with `role="alert"`.

`app/src/lib/TeamSetup.svelte`, props `{ onDone: () => void }`, shown in the transcript when the
open folder has no team (instead of today's sentence):

- Detects on mount and in a new language (same effect as `Workers.svelte` today).
- Title `Pick a team for <folder>` (`h2`), one muted sentence: a team is the agents that work in
  this folder; you give each one tasks by name.
- With saved teams: one row per team with its name, its helpers' `@names` and `Use`.
- The suggestion (heading `Suggested for this computer`; with saved teams `Or start a new one`):
  a card with the template's name, description, `AgentRows` of a draft copy, and the buttons
  `Use this team` (primary; the saved teams' `Use` is not primary), `Change it` (editor with this
  template) and `Other templates` (Team page). The suggestion is chosen when the first detection
  has arrived and does not jump afterwards; until then `Checking your CLIs…` with `role="status"`.
  When detection fails, the first template is shown.
- `Use my Codex login` sets that helper of the draft to `subscription`. A draft that was changed
  this way opens in the editor as the plain template; that is accepted.
- `Use this team` calls `store.adoptTeam(draft)`, `Use` calls `store.setTeam(id)`; busy state while
  saving, errors with `role="alert"`; then `onDone()`.

`app/src/lib/Starters.svelte`, props `{ team: Team; mentions: string[]; onPick: (text: string) => void }`,
shown when the folder has a team and nothing in the conversation (instead of today's paragraph):

- Title `What should be done first?`, muted: `Pick an example or write your own below. Enter sends it.`
- One button per helper, `@name` and the example by role; a click fills `@name example`:
  - researcher: `explain how this project is organized` / `jelaskan susunan proyek ini`
  - reviewer: `review the last changes in this folder` / `review perubahan terakhir di folder ini`
  - coder: `write a short README section about running this project` /
    `tulis bagian README singkat tentang cara menjalankan proyek ini`
  - tester: `run the tests and explain what fails` / `jalankan tesnya dan jelaskan yang gagal`
- For a role that writes, a muted note on the button: `writes files, can be undone` /
  `menulis file, bisa di-undo`; others `reads only` / `hanya membaca`. In write mode `read_only`
  the first note says `write mode is read only` / `mode tulis: baca saja`.
- `AgentRows` under it, only when an agent is not ready. Detects on mount as above.
- Last line muted: `/help` lists the commands; the main agent is in the **Terminal** tab.

`Conversation.svelte`: uses both; `onDone` focuses the message box after `tick()`; picking an
example sets the draft and focuses the box. `ProjectFileBanner` only when the folder has a team.
Under the message box, when there is no receiver and no unknown name: `Who should do it?` /
`Siapa yang mengerjakan?` and one small button per agent that puts `@name ` in front of the text
and focuses the box. The write mode button's title is the mode's help text and `(Shift+Tab)`.

## Task 4: first-run window, Team page, Settings (`FirstRun`, `App`, `Teams`, `Settings`)

`FirstRun.svelte`, new prop `onPickFolder: () => void` (from `App.svelte`):

- Language, title, then: `Mandor hands your tasks to the coding agents on this computer, such as
  Claude Code and Codex. They work in the folder you choose; you see every change and can undo it.`
- `On this computer`: one line per installed CLI, `✓ <name> <version>`, and for Claude Code and
  Codex `signed in` / `not signed in yet` when `saved_login` is known; then one muted line `Not
  installed: a, b, c`. When neither Claude Code nor Codex is installed: a sentence that Mandor needs
  one of them, both npm commands, and `Check again`.
- `<details>` closed, `Login modes and rules`: today's explanation and `WorkerTable`.
- Buttons: `Later`, and primary (autofocus) `Choose a project folder`, or `Continue` when there is a
  folder already. Primary closes the window, goes to the conversation, and without a folder opens
  the picker. `Later` and Escape focus `[data-after-forget]` after `tick()` when it exists.

`Teams.svelte`, new prop `onPickFolder`: a new team that was given to the open folder leads to the
conversation. With a team but no folder at all: a line `Next: choose the folder your team works in`
with the button `Choose a folder`, above the templates.

`Settings.svelte`: next to "saved in Credential Manager", when a folder is open, a small button
`Back to <folder>` that opens the conversation.

## Task 5: texts

`README.md` "First run" and "Team" bullets, and `CHANGELOG.md` Unreleased > Changed: one entry.

## Acceptance

- `npm --prefix app run check`, `npm --prefix app test`, `npm --prefix app run build` pass.
- In a browser with the Tauri stand-in, in both languages and at 1280 and 760 px: first run ->
  folder -> `Use this team` -> example -> Enter starts one task for that agent, using only the
  keyboard; focus is never on the body between the steps.
- A new folder with one saved team has it at once; with two teams it asks.
- An existing user with a team and tasks sees no change except the write mode title.

## Risks

- `--version` of a CLI may take seconds: nothing waits for detection except the suggestion.
- A folder change while a team is saved: `adoptTeam` keeps the folder it began with.
