//! `dalang run` end to end, with fake `claude` and `codex` binaries on PATH.

use std::path::{Path, PathBuf};

use dalang_adapters::HostEnv;
use serde_json::Value;

struct Env {
    bin: tempfile::TempDir,
    data: tempfile::TempDir,
    work: tempfile::TempDir,
    vars: Vec<(String, String)>,
}

fn fixture(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(path)
}

impl Env {
    fn new() -> Self {
        let bin = tempfile::tempdir().expect("tempdir");
        let data = tempfile::tempdir().expect("tempdir");
        let work = tempfile::tempdir().expect("tempdir");
        // Only the fake CLIs are on PATH, so a real claude or codex is never started.
        let mut vars = vec![
            (
                "PATH".to_string(),
                bin.path().to_string_lossy().into_owned(),
            ),
            (
                "DALANG_DATA_DIR".to_string(),
                data.path().to_string_lossy().into_owned(),
            ),
        ];
        let process = HostEnv::from_process();
        for name in [
            "SystemRoot",
            "PATHEXT",
            "TEMP",
            "TMP",
            "USERPROFILE",
            "HOME",
        ] {
            if let Some(v) = process.get(name) {
                vars.push((name.to_string(), v.to_string()));
            }
        }
        Self {
            bin,
            data,
            work,
            vars,
        }
    }

    fn set(&mut self, k: &str, v: &str) -> &mut Self {
        self.vars.push((k.into(), v.into()));
        self
    }

    /// Installs the fake CLI as `name`, printing `fixture` and exiting with `exit_code`.
    fn install(&self, name: &str, fixture_file: Option<&str>, exit_code: i32, hang: bool) {
        let src = PathBuf::from(env!("CARGO_BIN_EXE_fakecli"));
        let dst = self
            .bin
            .path()
            .join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
        std::fs::copy(&src, &dst).expect("copy fakecli");
        let config = serde_json::json!({
            "fixture": fixture_file.map(|f| fixture(f).to_string_lossy().into_owned()),
            "exit_code": exit_code,
            "hang": hang,
        });
        std::fs::write(
            self.bin.path().join(format!("{name}.fake.json")),
            config.to_string(),
        )
        .expect("write config");
    }

    fn record(&self, name: &str) -> Value {
        let text = std::fs::read_to_string(self.bin.path().join(format!("{name}.record.json")))
            .expect("the fake CLI did not run");
        serde_json::from_str(&text).expect("record json")
    }

    fn run(&self, extra: &[&str], stdin: &str) -> Run {
        let mut args: Vec<std::ffi::OsString> = vec!["dalang".into(), "run".into()];
        args.push("-C".into());
        args.push(self.work.path().into());
        args.extend(extra.iter().map(Into::into));
        let mut input = stdin.as_bytes();
        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = dalang_cli::main_with(
            args,
            HostEnv::from_pairs(self.vars.clone()),
            &mut input,
            &mut out,
            &mut err,
        );
        Run {
            code,
            stdout: String::from_utf8_lossy(&out).into_owned(),
            stderr: String::from_utf8_lossy(&err).into_owned(),
        }
    }

    fn only_run_dir(&self) -> PathBuf {
        let runs = self.data.path().join(dalang_cli::RUNS_DIR);
        let mut dirs: Vec<_> = std::fs::read_dir(&runs)
            .expect("runs dir")
            .filter_map(Result::ok)
            .map(|e| e.path())
            .collect();
        assert_eq!(dirs.len(), 1, "{dirs:?}");
        dirs.remove(0)
    }
}

#[derive(Debug)]
struct Run {
    code: i32,
    stdout: String,
    stderr: String,
}

impl Run {
    fn json(&self) -> Value {
        serde_json::from_str(&self.stdout).unwrap_or_else(|e| panic!("{e}: {self:?}"))
    }
}

fn names(record: &Value) -> Vec<String> {
    record["env_names"]
        .as_array()
        .expect("env_names")
        .iter()
        .filter_map(|v| v.as_str().map(String::from))
        .collect()
}

fn args(record: &Value) -> Vec<String> {
    record["args"]
        .as_array()
        .expect("args")
        .iter()
        .filter_map(|v| v.as_str().map(String::from))
        .collect()
}

fn read_json(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).expect("read")).expect("json")
}

#[test]
fn claude_read_only_task_succeeds_with_api_key_only() {
    let mut env = Env::new();
    env.set("ANTHROPIC_API_KEY", "sk-ant-test")
        .set("CLAUDE_CODE_OAUTH_TOKEN", "oauth-must-not-pass")
        .set("ANTHROPIC_AUTH_TOKEN", "must-not-pass")
        .set("OPENAI_API_KEY", "other-cli-key");
    env.install("claude", Some("claude/read_only_ok.jsonl"), 0, false);

    let r = env.run(
        &["--cli", "claude", "--kind", "review", "Jelaskan modul auth"],
        "",
    );
    assert_eq!(r.code, 0, "{r:?}");
    assert_eq!(
        r.stdout.trim(),
        "src/auth.rs exposes login() and nothing else."
    );
    assert!(
        r.stderr.starts_with("dalang: ok, claude with api_key"),
        "{}",
        r.stderr
    );

    let rec = env.record("claude");
    let a = args(&rec);
    assert_eq!(&a[..2], ["--bare", "-p"]);
    assert!(a.windows(2).any(|w| w == ["--permission-mode", "dontAsk"]));
    assert!(
        a.iter().all(|x| !x.contains("Jelaskan")),
        "prompt leaked into args: {a:?}"
    );
    assert!(
        rec["stdin"]
            .as_str()
            .expect("stdin")
            .contains("<<<GOAL\nJelaskan modul auth\nGOAL>>>")
    );

    let n = names(&rec);
    assert!(n.contains(&"ANTHROPIC_API_KEY".to_string()), "{n:?}");
    assert!(n.contains(&"DALANG_DEPTH".to_string()), "{n:?}");
    for secret in [
        "CLAUDE_CODE_OAUTH_TOKEN",
        "ANTHROPIC_AUTH_TOKEN",
        "OPENAI_API_KEY",
        "DALANG_DATA_DIR",
    ] {
        assert!(
            !n.contains(&secret.to_string()),
            "{secret} reached the worker: {n:?}"
        );
    }

    let dir = env.only_run_dir();
    for f in [
        "spec.json",
        "prompt.txt",
        "events.jsonl",
        "stderr.log",
        "result.json",
    ] {
        assert!(dir.join(f).is_file(), "missing {f}");
    }
    let spec = read_json(&dir.join("spec.json"));
    assert_eq!(spec["schema"], "dalang.spec/v0");
    assert_eq!(spec["prompt_version"], "dalang.prompt/v0");
    let result = read_json(&dir.join("result.json"));
    assert_eq!(result["status"], "ok");
    assert_eq!(result["summary_source"], "block");
    assert_eq!(result["usage"]["cost_usd"], 0.0123);
    assert_eq!(result["exit"]["code"], 0);
    let events = std::fs::read_to_string(dir.join("events.jsonl")).expect("events");
    assert_eq!(events.lines().count(), 5);
}

#[test]
fn json_flag_prints_result_json() {
    let mut env = Env::new();
    env.set("ANTHROPIC_API_KEY", "sk-ant-test");
    env.install("claude", Some("claude/read_only_ok.jsonl"), 0, false);
    let r = env.run(&["--cli", "claude", "--json", "--model", "sonnet", "x"], "");
    assert_eq!(r.code, 0, "{r:?}");
    let v = r.json();
    assert_eq!(v["schema"], "dalang.result/v0");
    assert_eq!(v["status"], "ok");
    assert_eq!(v["model"], "sonnet");
    assert_eq!(v["error"], Value::Null);
    assert_eq!(v["usage"]["input_tokens"], 1200);
    assert!(
        args(&env.record("claude"))
            .windows(2)
            .any(|w| w == ["--model", "sonnet"])
    );
}

#[test]
fn goal_can_come_from_stdin() {
    let mut env = Env::new();
    env.set("ANTHROPIC_API_KEY", "k");
    env.install("claude", Some("claude/read_only_ok.jsonl"), 0, false);
    let r = env.run(&["--cli", "claude"], "Tujuan dari stdin\n");
    assert_eq!(r.code, 0, "{r:?}");
    assert!(
        env.record("claude")["stdin"]
            .as_str()
            .expect("stdin")
            .contains("Tujuan dari stdin")
    );
}

#[test]
fn codex_api_key_mode_maps_openai_key_to_codex_api_key() {
    let mut env = Env::new();
    env.set("OPENAI_API_KEY", "sk-openai")
        .set("ANTHROPIC_API_KEY", "other");
    env.install("codex", Some("codex/read_only_ok.jsonl"), 0, false);
    let r = env.run(&["--cli", "codex", "--json", "Review src"], "");
    assert_eq!(r.code, 0, "{r:?}");
    let v = r.json();
    assert_eq!(v["auth_mode"], "api_key");
    assert_eq!(v["usage"]["reasoning_tokens"], 210);
    assert_eq!(v["usage"]["cost_source"], "unknown");
    let rec = env.record("codex");
    let n = names(&rec);
    assert!(n.contains(&"CODEX_API_KEY".to_string()));
    assert!(!n.contains(&"OPENAI_API_KEY".to_string()));
    assert!(!n.contains(&"ANTHROPIC_API_KEY".to_string()));
    let a = args(&rec);
    assert_eq!(a.first().map(String::as_str), Some("exec"));
    assert!(a.windows(2).any(|w| w == ["--sandbox", "read-only"]));
    assert_eq!(a.last().map(String::as_str), Some("-"));
}

#[test]
fn codex_subscription_mode_passes_no_key() {
    let mut env = Env::new();
    env.set("CODEX_API_KEY", "sk-should-not-pass");
    env.install("codex", Some("codex/read_only_ok.jsonl"), 0, false);
    let r = env.run(
        &["--cli", "codex", "--auth", "subscription", "--json", "x"],
        "",
    );
    assert_eq!(r.code, 0, "{r:?}");
    assert_eq!(r.json()["auth_mode"], "subscription");
    assert!(!names(&env.record("codex")).contains(&"CODEX_API_KEY".to_string()));
}

#[test]
fn subscription_is_denied_in_ci() {
    let mut env = Env::new();
    env.set("GITHUB_ACTIONS", "true");
    env.install("codex", Some("codex/read_only_ok.jsonl"), 0, false);
    let r = env.run(
        &["--cli", "codex", "--auth", "subscription", "--json", "x"],
        "",
    );
    assert_eq!(r.code, 3, "{r:?}");
    assert_eq!(r.json()["error"]["kind"], "tos_denied");
    assert!(
        !env.bin.path().join("codex.record.json").exists(),
        "the worker must not start"
    );
}

#[test]
fn second_subscription_task_is_busy() {
    let env = Env::new();
    env.install("codex", Some("codex/read_only_ok.jsonl"), 0, false);
    let locks = env.data.path().join("locks");
    std::fs::create_dir_all(&locks).expect("mkdir");
    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(locks.join("codex-subscription.lock"))
        .expect("open lock");
    let mut lock = fd_lock::RwLock::new(file);
    let _held = lock.try_write().expect("take lock");
    let r = env.run(
        &["--cli", "codex", "--auth", "subscription", "--json", "x"],
        "",
    );
    assert_eq!(r.code, 3, "{r:?}");
    assert_eq!(r.json()["error"]["kind"], "subscription_busy");
}

#[test]
fn claude_subscription_is_always_denied() {
    let env = Env::new();
    env.install("claude", Some("claude/read_only_ok.jsonl"), 0, false);
    let r = env.run(
        &["--cli", "claude", "--auth", "subscription", "--json", "x"],
        "",
    );
    assert_eq!(r.code, 3, "{r:?}");
    assert_eq!(r.json()["status"], "denied");
    assert!(!env.bin.path().join("claude.record.json").exists());
}

#[test]
fn missing_key_is_auth_missing() {
    let env = Env::new();
    env.install("claude", Some("claude/read_only_ok.jsonl"), 0, false);
    let r = env.run(&["--cli", "claude", "--json", "x"], "");
    assert_eq!(r.code, 4, "{r:?}");
    assert_eq!(r.json()["error"]["kind"], "auth_missing");
    assert_eq!(r.json()["status"], "unavailable");
}

#[test]
fn missing_cli_is_cli_not_found() {
    let mut env = Env::new();
    env.set("ANTHROPIC_API_KEY", "k");
    let r = env.run(&["--cli", "claude", "--json", "x"], "");
    assert_eq!(r.code, 4, "{r:?}");
    assert_eq!(r.json()["error"]["kind"], "cli_not_found");
}

#[test]
fn nested_run_is_refused() {
    let mut env = Env::new();
    env.set("ANTHROPIC_API_KEY", "k").set("DALANG_DEPTH", "1");
    env.install("claude", Some("claude/read_only_ok.jsonl"), 0, false);
    let r = env.run(&["--cli", "claude", "--json", "x"], "");
    assert_eq!(r.code, 3, "{r:?}");
    assert_eq!(r.json()["error"]["kind"], "recursion");
}

#[test]
fn hanging_worker_hits_the_idle_limit() {
    let mut env = Env::new();
    env.set("ANTHROPIC_API_KEY", "k");
    env.install("claude", None, 0, true);
    let r = env.run(
        &[
            "--cli",
            "claude",
            "--json",
            "--idle-timeout",
            "0.5",
            "--grace",
            "0.5",
            "x",
        ],
        "",
    );
    assert_eq!(r.code, 124, "{r:?}");
    assert_eq!(r.json()["error"]["kind"], "timeout_idle");
    assert_eq!(r.json()["status"], "timeout");
}

#[test]
fn exit_zero_without_answer_is_empty_output() {
    let mut env = Env::new();
    env.set("ANTHROPIC_API_KEY", "k");
    env.install("claude", None, 0, false);
    let r = env.run(&["--cli", "claude", "--json", "x"], "");
    assert_eq!(r.code, 1, "{r:?}");
    assert_eq!(r.json()["error"]["kind"], "empty_output");
}

#[test]
fn real_invalid_key_output_is_worker_exit() {
    let mut env = Env::new();
    env.set("ANTHROPIC_API_KEY", "bad");
    env.install("claude", Some("claude/real_invalid_key.jsonl"), 1, false);
    let r = env.run(&["--cli", "claude", "--json", "x"], "");
    assert_eq!(r.code, 1, "{r:?}");
    let v = r.json();
    assert_eq!(v["error"]["kind"], "worker_exit");
    assert!(
        v["error"]["message"]
            .as_str()
            .expect("msg")
            .contains("Invalid API key")
    );
}

#[test]
fn codex_turn_failed_is_reported() {
    let mut env = Env::new();
    env.set("CODEX_API_KEY", "k");
    env.install("codex", Some("codex/turn_failed.jsonl"), 1, false);
    let r = env.run(&["--cli", "codex", "--json", "x"], "");
    assert_eq!(r.code, 1, "{r:?}");
    assert!(
        r.json()["error"]["message"]
            .as_str()
            .expect("msg")
            .contains("quota")
    );
}

#[test]
fn empty_goal_is_a_usage_error_with_json() {
    let env = Env::new();
    let r = env.run(&["--cli", "codex", "--json"], "   \n");
    assert_eq!(r.code, 2, "{r:?}");
    assert_eq!(r.json()["error"]["kind"], "usage");
}

#[test]
fn bad_flags_exit_2_without_json() {
    let env = Env::new();
    let r = env.run(&["--cli", "opencode", "x"], "");
    assert_eq!(r.code, 2);
    assert!(r.stdout.is_empty());
    assert!(r.stderr.contains("invalid value"), "{}", r.stderr);
}
