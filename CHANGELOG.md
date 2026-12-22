# Changelog

## 0.1.1 - 2026-12-22

First release under the new name **Sasori CLI**. It does the same work as Dalang CLI 0.1.0;
only the names change. Prebuilt binaries for Windows (x86_64, with an MSI installer), macOS
(Intel, Apple silicon) and Linux (x86_64, arm64), and the one-line installers
(`install/install.sh`, `install/install.ps1`) now download `sasori-cli-<target>` archives
and install `sasori`.

If you used Dalang CLI 0.1.0, follow "Moving from Dalang" in the README: install `sasori`,
remove the old `dalang` binary, re-register the MCP server as `sasori`, rename `DALANG_*`
variables to `SASORI_*`, and move the data folder if you want to keep its history.

Note that the installers can't install v0.1.0 any more (`SASORI_VERSION=v0.1.0`), because
that release only has `dalang-cli-*` archives.

### Changed

- The project is renamed from Dalang CLI to **Sasori CLI**. Everything that carried the old
  name now says `sasori`:
  - binary `dalang` -> `sasori`, crates `dalang-*` -> `sasori-*`, repository
    `kele-dev/dalang-cli` -> `kele-dev/sasori-cli`, release archives
    `dalang-cli-<target>` -> `sasori-cli-<target>`, MSI `sasori-cli`.
  - MCP server name `dalang` -> `sasori`, tools `dalang_*` -> `sasori_*`
    (`sasori_workers`, `sasori_delegate`, `sasori_result`, `sasori_cancel`).
  - environment variables `DALANG_*` -> `SASORI_*` (`SASORI_DATA_DIR`,
    `SASORI_EXPERIMENTAL`, `SASORI_DEPTH`, `SASORI_LOG`, and the installer's `SASORI_VERSION`,
    `SASORI_INSTALL_DIR`, `SASORI_NO_MODIFY_PATH`). The old names are no longer read.
  - data folder `dalang` -> `sasori` (see "Moving from Dalang" in the README).
  - schema ids `dalang.spec/v0`, `dalang.prompt/v0`, `dalang.result/v0`,
    `dalang.workers/v0` -> `sasori.*/v0`, and the worker's closing block
    `<dalang-result>` -> `<sasori-result>`.
- The installer banner is a scorpion (sasori) instead of a wayang gunungan.

The new Windows MSI uses the same upgrade code, so installing it removes an MSI install of
Dalang CLI and its `PATH` entry.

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
