//! What the panel starts: which CLI, from where, with which environment.

use std::path::{Path, PathBuf};

use mandor_adapters::{HostEnv, adapter_for};
use mandor_core::{AuthMode, CliId, tr};

use crate::TermSpec;

/// Variables only Mandor's own workers read; the user's session does not get them.
const WORKER_ONLY_VARS: [&str; 3] = [
    "MANDOR_DEPTH",
    "MANDOR_EXPERIMENTAL",
    "MANDOR_CODEX_APP_SERVER",
];

/// The CLIs the panel can run. Each one is the user's own interactive session, which is
/// the one place a subscription login of Claude Code may be used.
pub fn panel_supports(cli: CliId) -> bool {
    matches!(cli, CliId::Claude | CliId::Codex)
}

/// Builds the session for `cli` in `cwd`.
///
/// With a subscription login the CLI's API key variables are removed, so it uses its own
/// saved login and nothing is billed to a key by accident. With an API key login one of
/// those variables must be set (in the environment or Credential Manager); Mandor passes
/// it on and nothing else. No flag that changes how the CLI logs in is ever added.
pub fn plan(
    cli: CliId,
    auth: AuthMode,
    host: &HostEnv,
    cwd: &Path,
    cols: u16,
    rows: u16,
) -> Result<TermSpec, String> {
    if !panel_supports(cli) {
        return Err(tr!(
            "The terminal panel can only run Claude Code and Codex; this team's main agent is {}",
            "Panel terminal baru bisa menjalankan Claude Code dan Codex; agen utama Tim ini {}",
            cli.display_name()
        ));
    }
    let adapter = adapter_for(cli).map_err(|e| e.message)?;
    let mut env = host.clone();
    for v in WORKER_ONLY_VARS {
        env.remove(v);
    }
    match auth {
        AuthMode::Subscription => {
            for v in adapter.api_key_vars() {
                env.remove(v);
            }
        }
        AuthMode::ApiKey => {
            if !adapter
                .api_key_vars()
                .iter()
                .any(|v| env.non_empty(v).is_some())
            {
                return Err(tr!(
                    "The main agent uses an API key, but {} is not set. Save it in Settings > API key",
                    "Agen utama memakai API key, tapi {} belum ada. Simpan di Pengaturan > API key",
                    adapter.api_key_vars().join(tr(" or ", " atau "))
                ));
            }
        }
    }
    env.set("TERM", "xterm-256color");
    env.set("COLORTERM", "truecolor");
    let program = mandor_proc::resolve_program(adapter.program(), host.get("PATH"), cwd)
        .ok_or_else(|| {
            tr!(
                "{} is not on PATH. Install it, then open the terminal again",
                "{} tidak ditemukan di PATH. Pasang dulu, lalu buka terminal lagi",
                cli.display_name()
            )
        })?;
    Ok(TermSpec {
        program,
        args: vec![],
        cwd: PathBuf::from(cwd),
        env: env
            .vars()
            .into_iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
        cols,
        rows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host_with(bin: &Path, extra: &[(&str, &str)]) -> HostEnv {
        let mut pairs = vec![("PATH".to_string(), bin.to_string_lossy().into_owned())];
        pairs.extend(extra.iter().map(|(k, v)| (k.to_string(), v.to_string())));
        HostEnv::from_pairs(pairs)
    }

    fn fake_cli(dir: &Path, name: &str) {
        let file = dir.join(if cfg!(windows) {
            format!("{name}.exe")
        } else {
            name.to_string()
        });
        std::fs::write(&file, "").expect("write");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        }
    }

    fn var<'a>(spec: &'a TermSpec, name: &str) -> Option<&'a str> {
        spec.env
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    #[test]
    fn a_subscription_session_gets_no_api_key() {
        let bin = tempfile::tempdir().expect("tmp");
        fake_cli(bin.path(), "claude");
        let host = host_with(
            bin.path(),
            &[
                ("ANTHROPIC_API_KEY", "sk-test"),
                ("MANDOR_DEPTH", "1"),
                ("HOME", "/h"),
            ],
        );
        let s = plan(
            CliId::Claude,
            AuthMode::Subscription,
            &host,
            bin.path(),
            80,
            24,
        )
        .expect("plan");
        assert_eq!(var(&s, "ANTHROPIC_API_KEY"), None);
        assert_eq!(var(&s, "MANDOR_DEPTH"), None);
        assert_eq!(var(&s, "HOME"), Some("/h"));
        assert_eq!(var(&s, "TERM"), Some("xterm-256color"));
        assert!(s.args.is_empty(), "no flags are added: {:?}", s.args);
        assert!(s.program.starts_with(bin.path()));
    }

    #[test]
    fn an_api_key_session_needs_the_key_and_keeps_it() {
        let bin = tempfile::tempdir().expect("tmp");
        fake_cli(bin.path(), "codex");
        let none = host_with(bin.path(), &[]);
        let err =
            plan(CliId::Codex, AuthMode::ApiKey, &none, bin.path(), 80, 24).expect_err("no key");
        assert!(err.contains("API key"), "{err}");
        let with = host_with(bin.path(), &[("OPENAI_API_KEY", "sk-x")]);
        let s = plan(CliId::Codex, AuthMode::ApiKey, &with, bin.path(), 80, 24).expect("plan");
        assert_eq!(var(&s, "OPENAI_API_KEY"), Some("sk-x"));
    }

    #[test]
    fn other_clis_and_missing_programs_are_refused() {
        let bin = tempfile::tempdir().expect("tmp");
        let host = host_with(bin.path(), &[]);
        let err = plan(CliId::Opencode, AuthMode::ApiKey, &host, bin.path(), 80, 24)
            .expect_err("opencode");
        assert!(err.contains("Claude Code and Codex"), "{err}");
        let err = plan(
            CliId::Claude,
            AuthMode::Subscription,
            &host,
            bin.path(),
            80,
            24,
        )
        .expect_err("missing");
        assert!(err.contains("not on PATH"), "{err}");
    }
}
