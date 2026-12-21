# Dalang CLI

Dalang CLI (`dalang`) is a local orchestrator that lets any coding CLI hand tasks to other
coding CLIs (Claude Code, Codex CLI, Antigravity CLI, OpenCode, omp) and pick the cheapest
CLI and model that can do each task. It is a single Rust binary with three entry points:
the `dalang` command, an MCP server (`dalang mcp`) and thin per-CLI skills.

Rule number one: Dalang never breaks a provider's terms of service. It never reads, copies
or proxies any CLI's credentials, and it only uses a subscription login where the
provider's terms allow it.

Status: under construction. Nothing is released yet.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for
inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed
as above, without any additional terms or conditions.
