# Changelog

## Unreleased

### Added

- The first build of the desktop app, **Mandor** (`mandor-dev.exe`, crate `mandor-dev` in
  `app/`): a Tauri 2 window with a Svelte 5 + TypeScript interface, a sidebar (Percakapan,
  Pekerja, Pengaturan) and a status line. The Pekerja page shows which worker CLIs are on
  PATH and which login modes the ToS table allows, from the same check as
  `mandor workers`. A tray icon opens the window or quits, and starting Mandor a second time
  shows the running window. Windows gets a per-user NSIS setup program (no admin rights,
  not code-signed yet); CI builds it on every pull request.

### Changed

- The project is renamed to **Mandor Dev**. The app and the command are called Mandor and
  `mandor`; the repository, packages and installers are called `mandor-dev`. Mandor
  becomes a Windows desktop app in v0.2 (see the Roadmap in the README); the command and
  the MCP server stay. Everything that said `sasori` (and before that `dalang`) now says
  `mandor`:
  - binary `sasori` -> `mandor`, crates `sasori-*` -> `mandor-*`, repository
    `kele-dev/sasori-cli` -> `kele-dev/mandor-dev`, release archives
    `sasori-cli-<target>` -> `mandor-cli-<target>`, MSI `mandor-cli`.
  - MCP server name `sasori` -> `mandor`, tools `sasori_*` -> `mandor_*`
    (`mandor_workers`, `mandor_delegate`, `mandor_result`, `mandor_cancel`).
  - environment variables `SASORI_*` -> `MANDOR_*` (`MANDOR_DATA_DIR`,
    `MANDOR_EXPERIMENTAL`, `MANDOR_DEPTH`, `MANDOR_LOG`, and the installer's
    `MANDOR_VERSION`, `MANDOR_INSTALL_DIR`, `MANDOR_NO_MODIFY_PATH`). The old names are no
    longer read.
  - schema ids `sasori.*/v0` -> `mandor.*/v0`, and the worker's closing block
    `<sasori-result>` -> `<mandor-result>`.
  - The library crates are marked `publish = false`.
- The data folder is now the `mandor` one. On the first run without `MANDOR_DATA_DIR`,
  Mandor moves the Sasori data folder, or else the Dalang one, there, so your task history
  stays. See "Moving from Dalang or Sasori" in the README.
- The installer banner is a mandor (site foreman) in a hard hat instead of a scorpion. The
  installers no longer talk about a private repository, and they say so when a release has
  no `mandor` build (as with Dalang v0.1.0).

The Windows MSI keeps the same upgrade code, so installing it removes an MSI install of
Dalang CLI or Sasori CLI and its `PATH` entry.

### Earlier in this cycle: Dalang CLI -> Sasori CLI (never released)

- The project was renamed from Dalang CLI to **Sasori CLI**. Everything that carried the old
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
