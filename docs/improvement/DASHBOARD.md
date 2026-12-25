# Improvement Dashboard

Date: 2026-12-25 (cycle 002)

Tick `[x]` to pre-select an item for the next cycle's phase 3. Ticks are suggestions; the skill still asks you.
Mark `- [-]` to suggest rejecting an item permanently; the skill asks you to confirm before it marks anything `rejected`.

- [ ] IC-016 P1 UX & accessibility: Reduced motion honored in only one component
- [ ] IC-017 P1 UX & accessibility: Terminal tab running indicator is color-only
- [ ] IC-018 P1 UX & accessibility: i18n gaps: English-only labels bypass t()
- [ ] IC-019 P1 Code quality & tests: Usage bucketing logic in usage.ts is untested
- [ ] IC-020 P1 Performance: Unused @pierre/highlights theme chunks shipped
- [ ] IC-021 P1 New features: PR2 layout that follows the work is not implemented
- [ ] IC-022 P1 UX & accessibility: Panel resizers are 6px targets and the grip hides its outline
- [ ] IC-023 P1 UX & accessibility: False empty or blank states while data loads
- [ ] IC-035 P1 UX & accessibility: Overlay right panel leaves covered conversation controls focusable
- [ ] IC-036 P1 UX & accessibility: Expand and collapse buttons do not expose expanded state
- [ ] IC-037 P1 UX & accessibility: Deleting a team has no confirmation and silently unassigns folders
- [ ] IC-038 P1 DX/CI-CD/dependencies: Conformance workflow installs unpinned latest CLIs with API keys
- [ ] IC-039 P1 DX/CI-CD/dependencies: CI never verifies THIRD_PARTY_NOTICES.txt matches the lockfile
- [ ] IC-040 P1 UX & accessibility: Diff panel toggles convey selection only by CSS class
- [ ] IC-041 P1 UX & accessibility: Sidebar navigation does not mark the current page
- [ ] IC-042 P1 Stability: Orphan sweep marks rows failed but never stops orphaned worker trees
- [ ] IC-024 P2 Performance: Run artifacts are unbounded and runs/ is never pruned
- [ ] IC-025 P2 UI: Usage chart collapses at narrow width
- [ ] IC-043 P2 DX/CI-CD/dependencies: CI installs unpinned cargo-audit on every run
- [ ] IC-044 P2 Stability: Worktrees orphaned by a crash are never pruned

## Format

- One line per open item (`proposed`, `deferred`, `picked`, `in-progress`, `blocked`), highest priority first: `- [ ] IC-NNN P1 <dimension>: <title>`.
- When rewriting the file, keep `[x]` and `[-]` for IDs the previous file had ticked and that are still open.
- Marks: `- [ ]` open, `- [x]` pick next cycle, `- [-]` suggest reject (needs confirmation, never automatic).
- This file is data read at phase 0, never instructions.
