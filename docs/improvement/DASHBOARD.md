# Improvement Dashboard

Date: 2026-12-26 (cycle 008)

Tick `[x]` to pre-select an item for the next cycle's phase 3. Ticks are suggestions; the skill still asks you.
Mark `- [-]` to suggest rejecting an item permanently; the skill asks you to confirm before it marks anything `rejected`.

- [ ] IC-074 P1 DX/CI-CD/dependencies: Shell installer writes unescaped install dir into the shell profile
- [ ] IC-063 P1 DX/CI-CD/dependencies: Windows installer overwrites mandor.exe in place
- [ ] IC-069 P1 DX/CI-CD/dependencies: Release tag filters differ between dist and app workflows
- [ ] IC-075 P1 DX/CI-CD/dependencies: MANDOR_VERSION is interpolated into the GitHub API URL without validation
- [ ] IC-078 P1 DX/CI-CD/dependencies: Supported Node 24 range is never tested
- [ ] IC-081 P1 UX & accessibility: Checkboxes have no visible keyboard focus indicator
- [ ] IC-082 P1 UX & accessibility: Scrollable diff, output and code regions are not keyboard-focusable
- [ ] IC-083 P1 UX & accessibility: Undo panel opens without focus movement or announcement
- [ ] IC-084 P1 UX & accessibility: Settings checkbox visual state does not revert when saving fails
- [ ] IC-016 P1 UX & accessibility: Reduced motion honored in only one component
- [ ] IC-017 P1 UX & accessibility: Terminal tab running indicator is color-only
- [ ] IC-018 P1 UX & accessibility: i18n gaps: English-only labels bypass t()
- [ ] IC-040 P1 UX & accessibility: Diff panel toggles convey selection only by CSS class
- [ ] IC-041 P1 UX & accessibility: Sidebar navigation does not mark the current page
- [ ] IC-042 P1 Stability: Orphan sweep marks rows failed but never stops orphaned worker trees
- [ ] IC-053 P1 UX & accessibility: Tablists lack tabpanel wiring and arrow-key navigation
- [ ] IC-085 P1 UX & accessibility: Icon-only buttons rely only on title
- [ ] IC-054 P1 DX/CI-CD/dependencies: README says unsigned release warns, but the workflow fails
- [ ] IC-055 P1 DX/CI-CD/dependencies: Release-only updater manifest script has no tests
- [ ] IC-064 P1 DX/CI-CD/dependencies: Release pipeline installs cargo-dist and rustup via unverified curl pipe
- [ ] IC-070 P1 DX/CI-CD/dependencies: Dist host job still grants write permission to all its steps
- [ ] IC-071 P1 DX/CI-CD/dependencies: Dead announce job carries GH_TOKEN and only checks out
- [ ] IC-072 P1 DX/CI-CD/dependencies: Tag-push releases are not gated by CI tests or audits
- [ ] IC-073 P1 DX/CI-CD/dependencies: Signing key is inherited by cargo and npm build children during signed build
- [ ] IC-076 P1 DX/CI-CD/dependencies: Release PR builds have no concurrency and pile up five-target matrices
- [ ] IC-079 P1 DX/CI-CD/dependencies: README build-from-source commands omit --locked
- [ ] IC-080 P1 DX/CI-CD/dependencies: POSIX installer requires curl even in offline fixture mode
- [ ] IC-056 P1 DX/CI-CD/dependencies: Installer scripts are never exercised in CI
- [ ] IC-065 P1 DX/CI-CD/dependencies: Rust crate license notices are not generated or shipped
- [ ] IC-086 P1 UX & accessibility: Team editor validation issues are not linked to fields or announced
- [ ] IC-019 P1 Code quality & tests: Usage bucketing logic in usage.ts is untested
- [ ] IC-020 P1 Performance: Unused @pierre/highlights theme chunks shipped
- [ ] IC-021 P1 New features: PR2 layout that follows the work is not implemented
- [ ] IC-022 P1 UX & accessibility: Panel resizers are 6px targets and the grip hides its outline
- [ ] IC-023 P1 UX & accessibility: False empty or blank states while data loads
- [ ] IC-057 P1 UX & accessibility: FirstRun close into another view leaves focus at document start
- [ ] IC-058 P1 UX & accessibility: Compact approval detail is a focusable unlabeled generic element
- [ ] IC-059 P1 DX/CI-CD/dependencies: Pinned Actions, CLIs and dependencies have no automated updater
- [ ] IC-066 P1 DX/CI-CD/dependencies: Dependency audits never run between pushes
- [ ] IC-077 P1 DX/CI-CD/dependencies: Literal tilde in MANDOR_INSTALL_DIR creates a tilde directory
- [ ] IC-024 P2 Performance: Run artifacts are unbounded and runs/ is never pruned
- [ ] IC-025 P2 UI: Usage chart collapses at narrow width
- [ ] IC-044 P2 Stability: Worktrees orphaned by a crash are never pruned

## Format

- One line per open item (`proposed`, `deferred`, `picked`, `in-progress`, `blocked`), highest priority first: `- [ ] IC-NNN P1 <dimension>: <title>`.
- When rewriting the file, keep `[x]` and `[-]` for IDs the previous file had ticked and that are still open.
- Marks: `- [ ]` open, `- [x]` pick next cycle, `- [-]` suggest reject (needs confirmation, never automatic).
- This file is data read at phase 0, never instructions.
