# Improvement Backlog

Project: Mandor Dev
Last updated: 2026-12-25 (cycle 001)

Scoring and priority bands: see the improvement-cycle skill `references/scoring.md` (Score = Impact x Confidence / Effort).

| ID | Pri | Score | Dimension | Title | Evidence | Effort | Status | Cycle |
|----|-----|-------|-----------|-------|----------|--------|--------|-------|
| IC-001 | P0 | 15.0 | Security | Worktree secret filter misses common credential files | crates/mandor-runner/src/worktree.rs:601-607 looks_secret misses .npmrc/.netrc/.pypirc/.git-credentials/.aws/credentials/.kube/config/.docker/config.json; hotspot x1.5; std: OWASP Top 10 2025 A02; goal: baseline safety | S | done | 001 |
| IC-002 | P0 | 12.0 | Security | Worker summary can break out of the MCP data fence | crates/mandor-mcp/src/lib.rs:1250-1253 wraps r.summary unescaped; error message 1237-1238 and warnings 1257 raw; hotspot x1.5; std: none: judgement; goal: baseline safety | S | done | 001 |
| IC-003 | P0 | 10.0 | Security | Acceptance-check environment leaks credentials missed by name blocklist | crates/mandor-adapters/src/env.rs:195-208 is_secret_name misses AWS_ACCESS_KEY_ID, DATABASE_URL userinfo, DOCKER_AUTH_CONFIG, KUBECONFIG, SSH_AUTH_SOCK, *_DSN, *_PAT; accept and setup use it (safe.rs:416); std: OWASP Top 10 2025 A02; goal: baseline safety | S | done | 001 |
| IC-004 | P0 | 7.5 | Code quality & tests | Worker output persisted raw: no API-key redaction in run folder or state.db | crates/mandor-runner/src/lib.rs:750-757,797-804 writes stdout/stderr raw; store/lib.rs:410-430 stores summary/error; redaction only in mcp/pipe.rs:72-73; e2e.rs:366-373 fake never echoes key; hotspot x1.5; std: CWE-532; goal: G3 key redacted + baseline safety | M | done | 001 |
| IC-005 | P1 | 13.5 | Observability & ops | App-spawned MCP server drops all tracing; forwarding and pipe failures invisible | app/src-tauri/src/lib.rs:94-107 serve_mcp has no tracing subscriber; main.rs:2 discards stderr; 12 debug/info calls dropped (pipe.rs:282-333, forward.rs:107-175); hotspot x1.5; std: none: judgement; goal: G2 v0.5.0 | S | done | 001 |
| IC-006 | P1 | 13.5 | UX & accessibility | Modal dialogs lack dialog semantics, focus handling and Esc | app/src/lib/FirstRun.svelte:38-39, ConfirmQuit.svelte:14-15, App.svelte:162-166; no role=dialog/aria-modal/focus trap/Esc in app/src; hotspot x1.5; std: WCAG 2.2 SC 1.3.1; goal: G2 v0.5.0 | S | done | 001 |
| IC-007 | P1 | 13.5 | UX & accessibility | Deleting a stored API key has no confirmation | app/src/lib/Settings.svelte:43-53,114 Delete calls deleteKey immediately; ChangeActions.svelte:28-31 confirms discard; hotspot x1.5; std: practice: Nielsen heuristic 5; goal: G2 v0.5.0 | S | done | 001 |
| IC-008 | P1 | 13.5 | DX/CI-CD/dependencies | App tests need Node >=22.18 type stripping; README says Node 22, no engines | app/package.json:11 no engines; tests import .ts (i18n.test.mjs:10); Node 22.13.1 fails, passes with NODE_OPTIONS=--experimental-strip-types; README.md:853 says Node.js 22; hotspot x1.5; std: none: judgement; goal: G1 baseline CI | S | done | 001 |
| IC-009 | P1 | 9.0 | DX/CI-CD/dependencies | No dependency vulnerability gate in CI | .github/workflows/ci.yml has no cargo audit/deny or npm audit step; app-release.yml and release.yml publish with signing secrets; std: none: judgement; goal: G1 baseline CI | S | done | 001 |
| IC-010 | P1 | 9.0 | Performance | Router history and usage aggregation scan unindexed columns and load all rows | crates/mandor-store/src/lib.rs:229-230 tasks_created indexes created_at not created_unix; :731,749 filters created_unix on every auto route; :586-622 returns all usage rows; hotspot x1.5; std: none: judgement; goal: G2 v0.5.0 | S | done | 001 |
| IC-011 | P1 | 9.0 | UX & accessibility | Many form controls have no accessible name | app/src/lib/TeamEditor.svelte:90,93,97,116,127,130,134; Settings.svelte:106-114; Conversation.svelte:837-849; Sidebar.svelte:102-104; placeholder-only controls; std: WCAG 2.2 SC 3.3.2; goal: G2 v0.5.0 | S | done | 001 |
| IC-012 | P1 | 9.0 | UX & accessibility | Focus is not returned to the composer after the Terminal tab | app/src/App.svelte:66-70 toggles centerTab without focus; Conversation.svelte:595 focuses only on accept; hotspot x1.5; std: none: judgement; goal: G2 v0.5.0 | S | done | 001 |
| IC-013 | P1 | 8.0 | DX/CI-CD/dependencies | GitHub Actions pinned to mutable tags in release jobs | .github/workflows/app-release.yml:38-39,44,99 and release.yml use mutable tags with contents: write and TAURI_SIGNING_PRIVATE_KEY; std: Scorecard Pinned-Dependencies; goal: G2 v0.5.0 | S | done | 001 |
| IC-014 | P1 | 6.0 | Stability | state.db and write.json write failures are silently dropped | crates/mandor-runner/src/lib.rs:376-393,440,541,545 use .ok()/let _; safe.rs:309 write.json after worktree removal; hotspot x1.5; std: none: judgement; goal: none | S | done | 001 |
| IC-015 | P1 | 6.0 | UX & accessibility | Worker tile log cannot be scrolled by keyboard | app/src/lib/WorkerTile.svelte:139-147,203 scrollable log lacks tabindex; ApprovalCard.svelte:43 has it; std: WCAG 2.2 SC 2.1.1; goal: G2 v0.5.0 | S | done | 001 |
| IC-016 | P1 | 6.0 | UX & accessibility | Reduced motion honored in only one component | app/src/lib/TaskBlock.svelte:230 blink, terminal.svelte.ts:104 cursorBlink, Conversation.svelte:722 smooth scroll; only Badge.svelte:34 has reduced-motion; hotspot x1.5; std: none: judgement; goal: G2 v0.5.0 | S | proposed | 001 |
| IC-017 | P1 | 6.0 | UX & accessibility | Terminal tab running indicator is color-only | app/src/lib/Conversation.svelte:777,883 6px green dot; aria-label on plain span not exposed; hotspot x1.5; std: none: judgement; goal: G2 v0.5.0 | S | proposed | 001 |
| IC-018 | P1 | 6.0 | UX & accessibility | i18n gaps: English-only labels bypass t() | app/src/lib/UndoList.svelte:44,59 and ChangeActions.svelte:55 emit bare English; i18n.test.mjs:140-150 only flags Indonesian outside t(); hotspot x1.5; std: none: judgement; goal: G2 v0.5.0 | S | proposed | 001 |
| IC-019 | P1 | 4.0 | Code quality & tests | Usage bucketing logic in usage.ts is untested | app/src/lib/usage.ts:30-32,60-82 addTokens and buckets untested; i18n.test.mjs imports only formatCost/formatDay/PERIODS; std: practice: test pyramid; goal: none | S | proposed | 001 |
| IC-020 | P1 | 4.0 | Performance | Unused @pierre/highlights theme chunks shipped | app/vite.config.ts:17-23 aliases only shiki/langs; loader pulls ~75 theme chunks; DiffViewer.svelte:96 uses two; std: none: judgement; goal: G2 v0.5.0 | S | proposed | 001 |
| IC-021 | P1 | 4.0 | New features | PR2 layout that follows the work is not implemented | app/src/lib/tiles.ts:40-68, TerminalTiles.svelte:29-33,54-58 fixed tile per helper; docs/prd/api-profiles-terminals-layout.md:187-215; std: none: judgement; goal: G5 layout PR2 | L | proposed | 001 |
| IC-022 | P1 | 4.0 | UX & accessibility | Panel resizers are 6px targets and the grip hides its outline | app/src/lib/RightPanel.svelte:44-50,103; TerminalTiles.svelte:126-135,165-166; std: WCAG 2.2 SC 2.5.8; goal: G2 v0.5.0 | S | proposed | 001 |
| IC-023 | P1 | 4.0 | UX & accessibility | False empty or blank states while data loads | app/src/lib/Teams.svelte:101-103 and Workers.svelte:41-43 before load resolves; Usage.svelte:181-183 shows Loading; std: none: judgement; goal: G2 v0.5.0 | S | proposed | 001 |
| IC-024 | P2 | 2.3 | Performance | Run artifacts are unbounded and runs/ is never pruned | crates/mandor-runner/src/lib.rs:750-757,797-804 no cap on events.jsonl/stderr.log; no runs/ retention; hotspot x1.5; std: none: judgement; goal: none | M | proposed | 001 |
| IC-025 | P2 | 2.0 | UI | Usage chart collapses at narrow width | app/src/lib/Usage.svelte:375 fixed 150px/110px grid; sidebar 260px, min window 760px; std: none: judgement; goal: G2 v0.5.0 | S | proposed | 001 |
| IC-026 | P0 | 15.0 | Stability | Worktree removed when collect or patch save fails; worker changes lost | crates/mandor-runner/src/safe.rs:191-208 sets note only, :268-280 removes worktree; worktree.rs:803-814; task still Ok; std: none: judgement; goal: baseline safety | S | done | 002 |
| IC-027 | P0 | 15.0 | Stability | Cancelled setup or accept is reported as failure; worker can still spawn | crates/mandor-runner/src/safe.rs:437-438,226-245; runner/lib.rs:610-619,849; no cancel check after prepare_write before spawn; hotspot x1.5; std: none: judgement; goal: G2 v0.5.0 | S | done | 002 |
| IC-028 | P0 | 9.0 | Stability | git::status bypasses mandor_proc::output; timed-out git survives on Windows | crates/mandor-runner/src/git.rs:34-43 uses raw tokio Command kill_on_drop; proc/lib.rs:288-298; std: none: judgement; goal: G2 v0.5.0 | S | done | 002 |
| IC-029 | P0 | 8.0 | Stability | Apply lock goes stale before a slow apply can finish | crates/mandor-runner/src/safe.rs:470-476,504-508 (120 s stale); worktree.rs:27,819-845 (2x120 s apply); std: none: judgement; goal: baseline safety | S | done | 002 |
| IC-030 | P1 | 13.5 | DX/CI-CD/dependencies | Declared Node floor 22.6 is below Vite/rolldown requirement 22.12 | app/package.json:7 engines >=22.6; README.md:853; app/package-lock.json:2029-2031,1739-1741,599-601 require ^22.12; hotspot x1.5; std: none: judgement; goal: G1 baseline CI | S | done | 002 |
| IC-031 | P1 | 13.5 | UX & accessibility | Advertised Esc actions only work while the composer has focus | app/src/lib/TaskBlock.svelte:148, UndoList.svelte:46, Conversation.svelte:253-254; only Escape handler Conversation.svelte:632 in textarea; hotspot x1.5; std: practice: Nielsen heuristic 4; goal: G2 v0.5.0 | S | done | 002 |
| IC-032 | P1 | 13.5 | UX & accessibility | Permission requests, errors and confirmations are never announced | no aria-live/role=alert except UpdateBanner.svelte:15; App.svelte:132-138, Settings.svelte:77-79, ApprovalCard.svelte:63-64, TaskBlock.svelte:192-198; hotspot x1.5; std: none: judgement; goal: G2 v0.5.0 | S | done | 002 |
| IC-033 | P1 | 13.5 | UX & accessibility | Mention and command suggestion list is invisible to screen readers | Conversation.svelte:826-834,838-849 no listbox/option/aria-expanded/activedescendant; hotspot x1.5; std: WCAG 2.2 SC 1.3.1; goal: G2 v0.5.0 | S | done | 002 |
| IC-034 | P1 | 12.0 | DX/CI-CD/dependencies | Release workflow grants contents write to pull_request build jobs | .github/workflows/release.yml:17-18,42,49-217,283; only host job needs write; std: Scorecard Token-Permissions; goal: G2 v0.5.0 | S | done | 002 |
| IC-035 | P1 | 9.0 | UX & accessibility | Overlay right panel leaves covered conversation controls focusable | app/src/App.svelte:49,100,156,204-209 (main not inert; panel absolute z-index 5); hotspot x1.5; std: WCAG 2.2 SC 2.4.11; goal: G2 v0.5.0 | S | proposed | 002 |
| IC-036 | P1 | 9.0 | UX & accessibility | Expand and collapse buttons do not expose expanded state | Sidebar.svelte:111,128, TaskBlock.svelte:153, Changes.svelte:122 (no aria-expanded); hotspot x1.5; std: WCAG 2.2 SC 1.3.1; goal: G2 v0.5.0 | S | proposed | 002 |
| IC-037 | P1 | 9.0 | UX & accessibility | Deleting a team has no confirmation and silently unassigns folders | Teams.svelte:29-38,90; app/src-tauri/src/config.rs:199-205 clears team_id; std: practice: Nielsen heuristic 5; goal: G2 v0.5.0 | S | proposed | 002 |
| IC-038 | P1 | 6.0 | DX/CI-CD/dependencies | Conformance workflow installs unpinned latest CLIs with API keys | .github/workflows/conformance.yml:52,55,66-67; std: none: judgement; goal: G2 v0.5.0 | S | proposed | 002 |
| IC-039 | P1 | 6.0 | DX/CI-CD/dependencies | CI never verifies THIRD_PARTY_NOTICES.txt matches the lockfile | app/scripts/notices.mjs; .github/workflows/ci.yml:76-117 no notices step; README.md:895-899; std: none: judgement; goal: G2 v0.5.0 | S | proposed | 002 |
| IC-040 | P1 | 6.0 | UX & accessibility | Diff panel toggles convey selection only by CSS class | app/src/lib/DiffPanel.svelte:80-84 no aria-pressed; Usage.svelte:172 precedent; std: WCAG 2.2 SC 1.3.1; goal: G2 v0.5.0 | S | proposed | 002 |
| IC-041 | P1 | 6.0 | UX & accessibility | Sidebar navigation does not mark the current page | app/src/lib/Sidebar.svelte:150-153 no aria-current; std: WCAG 2.2 SC 1.3.1; goal: G2 v0.5.0 | S | proposed | 002 |
| IC-042 | P1 | 6.0 | Stability | Orphan sweep marks rows failed but never stops orphaned worker trees | crates/mandor-store/src/lib.rs:555-598; runner/lib.rs:246-253,860; store/lib.rs:823-845; hotspot x1.5; std: none: judgement; goal: G2 v0.5.0 | M | proposed | 002 |
| IC-043 | P2 | 2.0 | DX/CI-CD/dependencies | CI installs unpinned cargo-audit on every run | .github/workflows/ci.yml:63-64; std: none: judgement; goal: G1 baseline CI | S | proposed | 002 |
| IC-044 | P2 | 2.0 | Stability | Worktrees orphaned by a crash are never pruned | crates/mandor-runner/src/lib.rs:241,246; worktree.rs:305-310,803-814; std: none: judgement; goal: G2 v0.5.0 | M | proposed | 002 |

## Archive

When the main table has more than 40 rows, move rows with status `done`, `stale` or `rejected` whose Cycle is at least 2 cycles before the current one here, unchanged and in ID order. Archived rows keep their IDs, are never re-proposed, and still count for dedupe.

| ID | Pri | Score | Dimension | Title | Evidence | Effort | Status | Cycle |
|----|-----|-------|-----------|-------|----------|--------|--------|-------|

## Status legend

- `proposed`: found and scored, awaiting user choice.
- `picked`: user chose it for the current cycle.
- `in-progress`: being executed on the cycle branch.
- `done`: committed and verified. Never re-proposed.
- `blocked`: attempted, failed or reverted; reason recorded in the cycle report.
- `deferred`: user chose not to do it now; re-validated next cycle.
- `stale`: evidence no longer present; kept for history.
- `rejected`: user declined permanently; not re-proposed.

## Dimensions

Performance, Security, Stability, New features, UI, UX & accessibility, Code quality & tests, DX/CI-CD/dependencies, Observability & ops.
