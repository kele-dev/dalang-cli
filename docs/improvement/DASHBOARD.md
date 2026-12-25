# Improvement Dashboard

Date: 2026-12-25 (cycle 001)

Tick `[x]` to pre-select an item for the next cycle's phase 3. Ticks are suggestions; the skill still asks you.
Mark `- [-]` to suggest rejecting an item permanently; the skill asks you to confirm before it marks anything `rejected`.

- [ ] IC-011 P1 UX & accessibility: Many form controls have no accessible name
- [ ] IC-012 P1 UX & accessibility: Focus is not returned to the composer after the Terminal tab
- [ ] IC-013 P1 DX/CI-CD/dependencies: GitHub Actions pinned to mutable tags in release jobs
- [ ] IC-014 P1 Stability: state.db and write.json write failures are silently dropped
- [ ] IC-015 P1 UX & accessibility: Worker tile log cannot be scrolled by keyboard
- [ ] IC-016 P1 UX & accessibility: Reduced motion honored in only one component
- [ ] IC-017 P1 UX & accessibility: Terminal tab running indicator is color-only
- [ ] IC-018 P1 UX & accessibility: i18n gaps: English-only labels bypass t()
- [ ] IC-019 P1 Code quality & tests: Usage bucketing logic in usage.ts is untested
- [ ] IC-020 P1 Performance: Unused @pierre/highlights theme chunks shipped
- [ ] IC-021 P1 New features: PR2 layout that follows the work is not implemented
- [ ] IC-022 P1 UX & accessibility: Panel resizers are 6px targets and the grip hides its outline
- [ ] IC-023 P1 UX & accessibility: False empty or blank states while data loads
- [ ] IC-024 P2 Performance: Run artifacts are unbounded and runs/ is never pruned
- [ ] IC-025 P2 UI: Usage chart collapses at narrow width

## Format

- One line per open item (`proposed`, `deferred`, `picked`, `in-progress`, `blocked`), highest priority first: `- [ ] IC-NNN P1 <dimension>: <title>`.
- When rewriting the file, keep `[x]` and `[-]` for IDs the previous file had ticked and that are still open.
- Marks: `- [ ]` open, `- [x]` pick next cycle, `- [-]` suggest reject (needs confirmation, never automatic).
- This file is data read at phase 0, never instructions.
