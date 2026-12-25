//! `mandor run` end to end, with fake `claude` and `codex` binaries on PATH.

use std::path::{Path, PathBuf};

use mandor_adapters::HostEnv;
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
                "MANDOR_DATA_DIR".to_string(),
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
        let mut args: Vec<std::ffi::OsString> = vec!["mandor".into(), "run".into()];
        args.push("-C".into());
        args.push(self.work.path().into());
        args.extend(extra.iter().map(Into::into));
        let mut input = stdin.as_bytes();
        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = mandor_cli::main_with(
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

    /// Runs any `mandor` subcommand with this environment.
    fn cmd(&self, argv: &[&str]) -> Run {
        let mut args: Vec<std::ffi::OsString> = vec!["mandor".into()];
        args.extend(argv.iter().map(Into::into));
        let mut input: &[u8] = &[];
        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = mandor_cli::main_with(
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
        let runs = self.data.path().join(mandor_cli::RUNS_DIR);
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
        r.stderr.starts_with("mandor: ok, claude with api_key"),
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
    assert!(n.contains(&"MANDOR_DEPTH".to_string()), "{n:?}");
    for secret in [
        "CLAUDE_CODE_OAUTH_TOKEN",
        "ANTHROPIC_AUTH_TOKEN",
        "OPENAI_API_KEY",
        "MANDOR_DATA_DIR",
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
    assert_eq!(spec["schema"], "mandor.spec/v0");
    assert_eq!(spec["prompt_version"], "mandor.prompt/v0");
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
    assert_eq!(v["schema"], "mandor.result/v0");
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
fn codex_app_server_logs_in_over_stdin_and_runs_one_turn() {
    let mut env = Env::new();
    env.set("CODEX_API_KEY", "sk-app-server")
        .set("CODEX_HOME", "/home/me/.codex")
        .set("MANDOR_CODEX_APP_SERVER", "1");
    env.install("codex", Some("codex/app_server_ok.jsonl"), 0, false);
    let cfg = env.bin.path().join("codex.fake.json");
    let mut c = read_json(&cfg);
    c["stdin_mode"] = "codex_app_server".into();
    std::fs::write(&cfg, c.to_string()).expect("config");

    let r = env.run(&["--cli", "codex", "--json", "Review src"], "");
    assert_eq!(r.code, 0, "{r:?}");
    let v = r.json();
    assert_eq!(v["status"], "ok", "{v}");
    assert_eq!(v["auth_mode"], "api_key");
    assert_eq!(v["summary"], "src has no problems.");
    assert_eq!(v["usage"]["input_tokens"], 1200);
    assert_eq!(v["usage"]["output_tokens"], 100);

    let rec = env.record("codex");
    let methods: Vec<&str> = rec["methods"]
        .as_array()
        .expect("methods")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert_eq!(
        methods,
        [
            "initialize",
            "initialized",
            "account/login/start",
            "thread/start",
            "turn/start"
        ]
    );
    assert_eq!(rec["login_key"], "<key>");
    assert_eq!(rec["thread_params"]["sandbox"], "read-only");
    assert_eq!(rec["thread_params"]["approvalPolicy"], "never");
    // The key reached the server over stdin only.
    let n = names(&rec);
    assert!(!n.contains(&"CODEX_API_KEY".to_string()));
    assert!(!n.contains(&"OPENAI_API_KEY".to_string()));
    assert!(!rec["args"].to_string().contains("sk-app-server"));
    // API key mode never touches the user's own Codex home.
    let home = rec["codex_home"].as_str().expect("CODEX_HOME");
    assert!(
        home.starts_with(&*env.data.path().to_string_lossy()),
        "{home}"
    );
    // Nothing in the run folder holds the key.
    for entry in std::fs::read_dir(env.only_run_dir()).expect("run dir") {
        let path = entry.expect("entry").path();
        if let Ok(text) = std::fs::read_to_string(&path) {
            assert!(!text.contains("sk-app-server"), "{}", path.display());
        }
    }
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
    env.set("ANTHROPIC_API_KEY", "k").set("MANDOR_DEPTH", "1");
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
    let r = env.run(&["--cli", "gemini", "x"], "");
    assert_eq!(r.code, 2);
    assert!(r.stdout.is_empty());
    assert!(r.stderr.contains("invalid value"), "{}", r.stderr);
}

#[test]
fn runs_are_recorded_and_mandor_result_reads_them() {
    let mut env = Env::new();
    env.set("CODEX_API_KEY", "sk-test");
    env.install("codex", Some("codex/read_only_ok.jsonl"), 0, false);
    let r = env.run(&["--cli", "codex", "--json", "Review it"], "");
    assert_eq!(r.code, 0, "{r:?}");
    let id = r.json()["task_id"].as_str().expect("task id").to_string();
    assert!(env.data.path().join("state.db").is_file());

    let again = env.cmd(&["result", &id, "--json"]);
    assert_eq!(again.code, 0, "{again:?}");
    assert_eq!(again.json()["task_id"], id.as_str());
    assert_eq!(again.json()["status"], "ok");

    let cancel = env.cmd(&["cancel", &id]);
    assert_eq!(cancel.code, 0, "{cancel:?}");
    assert!(cancel.stdout.contains("already ended"), "{cancel:?}");
}

#[test]
fn unknown_task_ids_exit_2() {
    let env = Env::new();
    let r = env.cmd(&["result", "01JG7Q2M8Z3V5W9K4T6R1B0C2D"]);
    assert_eq!(r.code, 2, "{r:?}");
    let r = env.cmd(&["result", "../../etc/passwd"]);
    assert_eq!(r.code, 2, "{r:?}");
    let r = env.cmd(&["cancel", "01JG7Q2M8Z3V5W9K4T6R1B0C2D"]);
    assert_eq!(r.code, 2, "{r:?}");
}

#[test]
fn workers_report_lists_every_cli_without_reading_keys() {
    let mut env = Env::new();
    env.set("CODEX_API_KEY", "sk-secret-value");
    env.install("codex", Some("codex/read_only_ok.jsonl"), 0, false);
    let r = env.cmd(&["workers", "--json"]);
    assert_eq!(r.code, 0, "{r:?}");
    assert!(!r.stdout.contains("sk-secret-value"));
    let v = r.json();
    assert_eq!(v["schema"], "mandor.workers/v0");
    let workers = v["workers"].as_array().expect("workers");
    assert_eq!(workers.len(), 5);
    let codex = workers.iter().find(|w| w["cli"] == "codex").expect("codex");
    assert_eq!(codex["installed"], true);
    assert_eq!(codex["modes"][0]["auth"], "api_key");
    assert_eq!(codex["modes"][0]["usable"], true);
    let claude = workers
        .iter()
        .find(|w| w["cli"] == "claude")
        .expect("claude");
    assert_eq!(claude["installed"], false);
    assert_eq!(claude["modes"][1]["auth"], "subscription");
    assert_eq!(claude["modes"][1]["usable"], false);

    let text = env.cmd(&["workers"]);
    assert_eq!(text.code, 0);
    assert!(text.stdout.contains("codex (Codex CLI)"), "{}", text.stdout);
}

#[test]
fn files_changed_during_a_read_only_task_give_a_warning() {
    let Some(git) = HostEnv::from_process().get("PATH").and_then(|p| {
        std::env::split_paths(p)
            .map(|d| d.join(format!("git{}", std::env::consts::EXE_SUFFIX)))
            .find(|g| g.is_file())
    }) else {
        eprintln!("git not found; skipping");
        return;
    };
    let mut env = Env::new();
    let git_dir = git.parent().expect("git dir").to_path_buf();
    let path = std::env::join_paths([env.bin.path().to_path_buf(), git_dir])
        .expect("join")
        .to_string_lossy()
        .into_owned();
    env.set("PATH", &path).set("CODEX_API_KEY", "sk-test");
    let init = std::process::Command::new(&git)
        .args(["init", "-q"])
        .current_dir(env.work.path())
        .status()
        .expect("git init");
    assert!(init.success());
    env.install("codex", Some("codex/read_only_ok.jsonl"), 0, false);
    // The fake CLI writes a file in its working directory, as a misbehaving worker would.
    let cfg = env.bin.path().join("codex.fake.json");
    let mut v: Value = read_json(&cfg);
    v["write_file"] = Value::from("written-by-worker.txt");
    std::fs::write(&cfg, v.to_string()).expect("write config");

    let r = env.run(&["--cli", "codex", "--json", "Review it"], "");
    assert_eq!(r.code, 0, "{r:?}");
    let warnings = r.json()["warnings"].as_array().expect("warnings").clone();
    assert_eq!(warnings.len(), 1, "{r:?}");
    assert!(
        warnings[0]
            .as_str()
            .is_some_and(|w| w.contains("written-by-worker.txt")),
        "{warnings:?}"
    );
}

/// Sets one extra key in a fake CLI's config.
fn configure(env: &Env, name: &str, key: &str, value: Value) {
    let cfg = env.bin.path().join(format!("{name}.fake.json"));
    let mut v = read_json(&cfg);
    v[key] = value;
    std::fs::write(&cfg, v.to_string()).expect("write config");
}

#[test]
fn experimental_adapters_are_off_by_default() {
    let mut env = Env::new();
    env.set("ANTHROPIC_API_KEY", "k");
    env.install("opencode", Some("opencode/read_only_ok.jsonl"), 0, false);
    let r = env.run(
        &[
            "--cli",
            "opencode",
            "--model",
            "anthropic/x",
            "--json",
            "Review",
        ],
        "",
    );
    assert_eq!(r.code, 4, "{r:?}");
    assert_eq!(r.json()["error"]["kind"], "adapter_disabled");
    assert!(
        !env.bin.path().join("opencode.record.json").exists(),
        "the CLI must not start"
    );
}

#[test]
fn antigravity_runs_only_with_its_own_login() {
    let mut env = Env::new();
    env.set("GEMINI_API_KEY", "must-not-pass")
        .set("ANTHROPIC_API_KEY", "must-not-pass");
    env.install("agy", Some("agy/read_only_ok.jsonl"), 0, false);

    let denied = env.run(&["--cli", "agy", "--experimental", "--json", "Review"], "");
    assert_eq!(denied.code, 3, "{denied:?}");
    assert_eq!(denied.json()["error"]["kind"], "tos_denied");

    let r = env.run(
        &[
            "--cli",
            "agy",
            "--experimental",
            "--auth",
            "subscription",
            "--json",
            "Review the auth module",
        ],
        "",
    );
    assert_eq!(r.code, 0, "{r:?}");
    assert_eq!(r.json()["auth_mode"], "subscription");
    assert_eq!(r.json()["session_id"], "conv-0001");
    let rec = env.record("agy");
    assert!(args(&rec).contains(&"--sandbox".to_string()));
    assert!(
        !names(&rec).iter().any(|n| n.ends_with("_API_KEY")),
        "{rec}"
    );
    let stdin = rec["stdin"].as_str().expect("stdin");
    let event: Value = serde_json::from_str(stdin.trim()).expect("one json line");
    assert_eq!(event["event"], "user");
    assert!(
        event["message"]["content"]
            .as_str()
            .is_some_and(|c| c.contains("Review the auth module"))
    );
}

#[test]
fn antigravity_subscription_is_off_in_ci() {
    let mut env = Env::new();
    env.set("CI", "true").set("MANDOR_EXPERIMENTAL", "agy");
    env.install("agy", Some("agy/read_only_ok.jsonl"), 0, false);
    let r = env.run(
        &["--cli", "agy", "--auth", "subscription", "--json", "Review"],
        "",
    );
    assert_eq!(r.code, 3, "{r:?}");
    assert_eq!(r.json()["error"]["kind"], "tos_denied");
}

#[test]
fn opencode_runs_isolated_with_only_the_model_providers_key() {
    let mut env = Env::new();
    env.set("MANDOR_EXPERIMENTAL", "opencode,omp")
        .set("ANTHROPIC_API_KEY", "sk-ant")
        .set("OPENAI_API_KEY", "sk-other");
    env.install("opencode", Some("opencode/read_only_ok.jsonl"), 0, false);
    let r = env.run(
        &[
            "--cli",
            "opencode",
            "--model",
            "anthropic/claude-x",
            "--json",
            "Review",
        ],
        "",
    );
    assert_eq!(r.code, 0, "{r:?}");
    assert_eq!(r.json()["usage"]["cost_source"], "reported");
    let rec = env.record("opencode");
    let n = names(&rec);
    assert!(n.contains(&"ANTHROPIC_API_KEY".to_string()));
    assert!(!n.contains(&"OPENAI_API_KEY".to_string()));
    assert!(n.contains(&"OPENCODE_DB".to_string()));
    assert!(n.contains(&"OPENCODE_CONFIG_DIR".to_string()));
    assert!(args(&rec).contains(&"plan".to_string()));
    assert!(!args(&rec).contains(&"--auto".to_string()));
    assert!(rec["stdin"].as_str().is_some_and(|s| s.contains("Review")));
    assert!(!args(&rec).iter().any(|a| a.contains("Review")));
    assert!(env.data.path().join("isolated/opencode/config").is_dir());
}

#[test]
fn opencode_needs_a_provider_model() {
    let mut env = Env::new();
    env.set("MANDOR_EXPERIMENTAL", "all");
    env.install("opencode", Some("opencode/read_only_ok.jsonl"), 0, false);
    let r = env.run(&["--cli", "opencode", "--json", "Review"], "");
    assert_eq!(r.code, 2, "{r:?}");
    assert_eq!(r.json()["error"]["kind"], "usage");
}

#[test]
fn omp_keeps_stdin_open_until_its_prompt_result() {
    let mut env = Env::new();
    env.set("MANDOR_EXPERIMENTAL", "omp")
        .set("OPENAI_API_KEY", "sk-openai")
        .set("ANTHROPIC_OAUTH_TOKEN", "never");
    env.install("omp", Some("omp/read_only_ok.jsonl"), 0, false);
    configure(&env, "omp", "stdin_mode", Value::from("first_line"));
    let r = env.run(
        &[
            "--cli",
            "omp",
            "--model",
            "openai/gpt-x",
            "--idle-timeout",
            "10",
            "--json",
            "Review",
        ],
        "",
    );
    // The fake exits only after stdin closes, so a hang here would be timeout_idle.
    assert_eq!(r.code, 0, "{r:?}");
    assert_eq!(r.json()["model"], "openai/gpt-x");
    let rec = env.record("omp");
    let line: Value =
        serde_json::from_str(rec["stdin"].as_str().expect("stdin").trim()).expect("prompt command");
    assert_eq!(line["type"], "prompt");
    let n = names(&rec);
    assert!(n.contains(&"PI_CODING_AGENT_DIR".to_string()));
    assert!(!n.contains(&"ANTHROPIC_OAUTH_TOKEN".to_string()));
}

#[test]
fn omp_prompt_error_is_a_worker_error() {
    let mut env = Env::new();
    env.set("MANDOR_EXPERIMENTAL", "omp")
        .set("ANTHROPIC_API_KEY", "sk-bad");
    env.install("omp", Some("omp/prompt_error.jsonl"), 0, false);
    configure(&env, "omp", "stdin_mode", Value::from("first_line"));
    let r = env.run(
        &["--cli", "omp", "--model", "anthropic/x", "--json", "Review"],
        "",
    );
    assert_eq!(r.code, 1, "{r:?}");
    assert_eq!(r.json()["error"]["kind"], "worker_error");
}

#[test]
fn usage_reads_the_model_usage_of_a_run() {
    let mut env = Env::new();
    env.set("ANTHROPIC_API_KEY", "sk-ant-test");
    env.install("claude", Some("claude/model_usage_ok.jsonl"), 0, false);
    let r = env.run(&["--cli", "claude", "--json", "Jelaskan modul auth"], "");
    assert_eq!(r.code, 0, "{r:?}");

    let json = env.cmd(&["usage", "--json"]);
    assert_eq!(json.code, 0, "{json:?}");
    assert_eq!(json.json()["total"]["runs"], 1);
    assert_eq!(json.json()["models"].as_array().map(Vec::len), Some(2));

    let text = env.cmd(&["usage"]);
    assert_eq!(text.code, 0, "{text:?}");
    assert!(text.stdout.contains("claude-sonnet-4-5"), "{text:?}");
    assert!(text.stdout.contains("claude-haiku-4-5"), "{text:?}");

    let bad = env.cmd(&["usage", "--since", "x"]);
    assert_eq!(bad.code, 2, "{bad:?}");
}

/// Writes `config.toml` into this test's own data folder.
fn write_config(env: &Env, text: &str) {
    std::fs::write(
        env.data.path().join(mandor_core::catalog::CONFIG_FILE),
        text,
    )
    .expect("write config.toml");
}

/// The example of the PRD: a subscription worker in tier 1 and a priced API worker.
const PRD_EXAMPLE: &str = r#"
[router.min_tier]
review = 1

[[workers]]
id = "codex-chatgpt"
cli = "codex"
tier = 1
auth = "subscription"
good_at = ["explore", "edit", "test"]

[[workers]]
id = "codex-api"
cli = "codex"
model = "gpt-5"
tier = 2
good_at = ["review", "research"]
price = { input = 1.25, output = 10.0, cached_input = 0.125 }
"#;

const CODEX_PRICED: &str = r#"
[[workers]]
id = "codex"
cli = "codex"
tier = 2
good_at = ["explore", "test", "edit", "review", "research"]
price = { input = 1.25, output = 10.0, cached_input = 0.125 }
"#;

/// Two workers that both do explore: a cheap Claude first, then Codex in `second_tier`.
fn two_workers(second_tier: u8) -> String {
    format!(
        r#"
[[workers]]
id = "claude-cheap"
cli = "claude"
model = "haiku"
tier = 1
good_at = ["explore"]

[[workers]]
id = "codex-backup"
cli = "codex"
tier = {second_tier}
good_at = ["explore"]
"#
    )
}

#[test]
fn catalog_auto_explore_picks_the_cheapest_ready_worker() {
    let mut env = Env::new();
    env.set("ANTHROPIC_API_KEY", "sk-ant-test");
    env.install("claude", Some("claude/read_only_ok.jsonl"), 0, false);
    let r = env.run(&["Jelaskan modul auth"], "");
    assert_eq!(r.code, 0, "{r:?}");
    assert!(
        r.stderr
            .contains("mandor: auto chose claude-haiku (claude, haiku, api_key): "),
        "{}",
        r.stderr
    );
    let a = args(&env.record("claude"));
    assert!(a.windows(2).any(|w| w == ["--model", "haiku"]), "{a:?}");
    let result = read_json(&env.only_run_dir().join("result.json"));
    assert_eq!(result["route"]["worker"], "claude-haiku");
}

#[test]
fn catalog_review_with_only_codex_picks_builtin_codex() {
    let mut env = Env::new();
    env.set("CODEX_API_KEY", "sk-test");
    env.install("codex", Some("codex/read_only_ok.jsonl"), 0, false);
    let r = env.run(&["--kind", "review", "--json", "Review src"], "");
    assert_eq!(r.code, 0, "{r:?}");
    assert!(
        r.stderr
            .contains("mandor: auto chose codex (codex, default model, api_key): "),
        "{}",
        r.stderr
    );
    assert_eq!(r.json()["route"]["worker"], "codex");
}

#[test]
fn catalog_subscription_worker_in_tier_one_needs_no_key() {
    let env = Env::new();
    write_config(&env, PRD_EXAMPLE);
    env.install("codex", Some("codex/read_only_ok.jsonl"), 0, false);
    let r = env.run(&["--json", "Review src"], "");
    assert_eq!(r.code, 0, "{r:?}");
    let v = r.json();
    assert_eq!(v["route"]["worker"], "codex-chatgpt");
    assert_eq!(v["auth_mode"], "subscription");
    let rec = env.record("codex");
    assert!(
        !names(&rec).iter().any(|n| n.ends_with("_API_KEY")),
        "{rec}"
    );
}

#[test]
fn catalog_broken_config_stops_auto_but_not_an_explicit_worker() {
    let mut env = Env::new();
    env.set("CODEX_API_KEY", "sk-test");
    env.install("codex", Some("codex/read_only_ok.jsonl"), 0, false);
    write_config(&env, "[[workers]]\nid = \"codex\"\ncli = \n");
    let auto = env.run(&["--json", "Review src"], "");
    assert_eq!(auto.code, 2, "{auto:?}");
    let path = env.data.path().join(mandor_core::catalog::CONFIG_FILE);
    assert!(
        auto.stderr.contains(&path.display().to_string()),
        "{}",
        auto.stderr
    );
    let explicit = env.run(&["--cli", "codex", "--json", "Review src"], "");
    assert_eq!(explicit.code, 0, "{explicit:?}");
}

#[test]
fn catalog_nothing_installed_is_no_worker_and_makes_no_run() {
    let env = Env::new();
    let r = env.run(&["Review src"], "");
    assert_eq!(r.code, 4, "{r:?}");
    assert!(r.stderr.contains("no_worker"), "{}", r.stderr);
    for id in ["claude-haiku", "claude-sonnet", "codex", "claude-opus"] {
        assert!(r.stderr.contains(id), "{id} missing: {}", r.stderr);
    }
    assert!(!env.data.path().join(mandor_cli::RUNS_DIR).exists());
}

#[test]
fn catalog_auto_with_model_or_auth_is_a_usage_error() {
    let mut env = Env::new();
    env.set("ANTHROPIC_API_KEY", "sk-ant-test");
    env.install("claude", Some("claude/read_only_ok.jsonl"), 0, false);
    let model = env.run(&["--cli", "auto", "--model", "x", "Review"], "");
    assert_eq!(model.code, 2, "{model:?}");
    assert!(model.stdout.is_empty());
    assert!(
        model.stderr.contains("--model and --auth need --cli"),
        "{}",
        model.stderr
    );
    let auth = env.run(&["--cli", "auto", "--auth", "subscription", "Review"], "");
    assert_eq!(auth.code, 2, "{auth:?}");
    assert!(auth.stderr.contains("need --cli"), "{}", auth.stderr);
    assert!(!env.data.path().join(mandor_cli::RUNS_DIR).exists());
}

/// The first worker fails five times, so it is left out and the sixth task goes to the second.
fn failover_after_five_failures(second_tier: u8) {
    let mut env = Env::new();
    env.set("ANTHROPIC_API_KEY", "sk-ant-test")
        .set("CODEX_API_KEY", "sk-test");
    write_config(&env, &two_workers(second_tier));
    env.install("claude", None, 1, false);
    env.install("codex", Some("codex/read_only_ok.jsonl"), 0, false);
    for run in 1..=5 {
        let r = env.run(&["--json", "Review src"], "");
        assert_eq!(r.code, 1, "run {run}: {r:?}");
        assert_eq!(r.json()["route"]["worker"], "claude-cheap", "run {run}");
    }
    let sixth = env.run(&["--json", "Review src"], "");
    assert_eq!(sixth.code, 0, "{sixth:?}");
    assert_eq!(sixth.json()["route"]["worker"], "codex-backup");
}

#[test]
fn catalog_failing_tier_one_worker_hands_over_after_five_tasks() {
    failover_after_five_failures(1);
}

#[test]
fn catalog_failing_tier_one_worker_hands_over_to_tier_two() {
    failover_after_five_failures(2);
}

#[test]
fn catalog_price_reaches_result_state_and_usage() {
    let mut env = Env::new();
    env.set("CODEX_API_KEY", "sk-test");
    write_config(&env, CODEX_PRICED);
    env.install("codex", Some("codex/read_only_ok.jsonl"), 0, false);
    // 6,200 uncached input at 1.25, 12,000 cached at 0.125, 640 output at 10 (per 1M tokens).
    let expected = 0.01565;
    let r = env.run(&["--cli", "codex", "--json", "Review src"], "");
    assert_eq!(r.code, 0, "{r:?}");
    let v = r.json();
    let cost = v["usage"]["cost_usd"].as_f64().expect("cost");
    assert!((cost - expected).abs() < 1e-9, "{cost}");
    assert_eq!(v["usage"]["cost_source"], "catalog");

    let result = read_json(&env.only_run_dir().join("result.json"));
    let stored = result["usage"]["cost_usd"].as_f64().expect("stored cost");
    assert!((stored - expected).abs() < 1e-9, "{stored}");
    assert_eq!(result["usage"]["cost_source"], "catalog");

    assert!(env.data.path().join("state.db").is_file());
    let usage = env.cmd(&["usage", "--json", "--since", "all"]);
    assert_eq!(usage.code, 0, "{usage:?}");
    assert_eq!(usage.json()["total"]["runs"], 1);
    let total = usage.json()["total"]["cost_usd"].as_f64().expect("total");
    assert!((total - expected).abs() < 1e-9, "{total}");
}

#[test]
fn catalog_config_check_without_a_file_shows_the_built_in_list() {
    let env = Env::new();
    let text = env.cmd(&["config", "check"]);
    assert_eq!(text.code, 0, "{text:?}");
    assert!(
        text.stdout
            .contains("not found, so the built-in values are used"),
        "{}",
        text.stdout
    );
    assert!(
        text.stdout.contains("Workers (built in):"),
        "{}",
        text.stdout
    );
    assert!(text.stdout.contains("claude-haiku"), "{}", text.stdout);

    let json = env.cmd(&["config", "check", "--json"]);
    assert_eq!(json.code, 0, "{json:?}");
    let v = json.json();
    assert_eq!(v["schema"], "mandor.config/v0");
    assert_eq!(v["found"], false);
    assert_eq!(v["workers_source"], "built_in");
    assert_eq!(v["workers"].as_array().map(Vec::len), Some(4));
}

#[test]
fn catalog_config_check_and_workers_read_the_file() {
    let env = Env::new();
    write_config(&env, PRD_EXAMPLE);
    let text = env.cmd(&["config", "check"]);
    assert_eq!(text.code, 0, "{text:?}");
    assert!(
        text.stdout.contains("Workers (config.toml):"),
        "{}",
        text.stdout
    );
    assert!(text.stdout.contains("codex-chatgpt"), "{}", text.stdout);
    assert!(
        text.stdout.contains("review 1 (config.toml)"),
        "{}",
        text.stdout
    );

    let json = env.cmd(&["config", "check", "--json"]);
    assert_eq!(json.code, 0, "{json:?}");
    let v = json.json();
    assert_eq!(v["found"], true);
    assert_eq!(v["workers_source"], "config_file");
    assert_eq!(v["workers"].as_array().map(Vec::len), Some(2));

    let workers = env.cmd(&["workers"]);
    assert_eq!(workers.code, 0, "{workers:?}");
    assert!(
        workers.stdout.contains("Catalog for auto ("),
        "{}",
        workers.stdout
    );
    assert!(
        workers.stdout.contains("codex-api: tier 2"),
        "{}",
        workers.stdout
    );
}
