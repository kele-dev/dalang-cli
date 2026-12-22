# Changelog

## 0.1.0 - 2026-12-22

First release. Prebuilt binaries for Windows (x86_64, with an MSI installer), macOS (Intel,
Apple silicon) and Linux (x86_64, arm64), and one-line installers for macOS, Linux and
Windows (`install/install.sh`, `install/install.ps1`) that check the SHA-256 and put
`dalang` on `PATH`.

### Added

- `dalang run`: runs one read-only task (`explore`, `review`, `research`) on Claude Code or
  Codex CLI, supervises the whole process tree (Windows Job Objects, Unix process groups)
  and returns a normalized `result.json` (`dalang.result/v0`) with fixed exit codes.
- `dalang mcp`: MCP server on stdio with `dalang_workers`, `dalang_delegate`,
  `dalang_result` and `dalang_cancel`, so a main CLI can hand work to another CLI.
- `dalang result`, `dalang cancel` and `dalang workers`.
- `state.db` (SQLite) records every task, its run and its token usage.
- ToS policy table compiled into the binary: Claude Code only with an API key; Codex
  subscription is opt-in, personal use, one task at a time.
- Experimental adapters for Antigravity CLI (`agy`), OpenCode and omp, off unless
  `DALANG_EXPERIMENTAL` or `--experimental` is set.
