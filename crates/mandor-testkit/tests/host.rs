//! The `TaskHost` hooks of a `MandorServer`, with fake worker CLIs on PATH.
//!
//! A recording host sees every call; the tests check the order, the refusals, the pause and
//! a panicking hook.

use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use mandor_adapters::HostEnv;
use mandor_core::{AgentEvent, ApplyState, WriteOutcome};
use mandor_mcp::{MandorServer, TaskHost};
use mandor_runner::{Finished, Runner, Task, TaskRequest};
use rmcp::ServiceExt;
use rmcp::model::{CallToolRequestParams, CallToolResult};
use rmcp::service::{RoleClient, RunningService};
use serde_json::{Value, json};
use tokio::sync::watch;

/// (hook name, task id), in the order the hooks ran.
type Log = Arc<Mutex<Vec<(String, String)>>>;

/// Records every hook. `refuse_apply` refuses every apply; `pause` holds the queue while its
/// value is true; `panic_on_running` panics on the first `running` call.
struct Rec {
    runner: Arc<Runner>,
    log: Log,
    refuse_apply: bool,
    pause: Option<watch::Receiver<bool>>,
    panic_on_running: bool,
    panicked: AtomicBool,
}

impl Rec {
    fn new(runner: Arc<Runner>) -> Self {
        Self {
            runner,
            log: Log::default(),
            refuse_apply: false,
            pause: None,
            panic_on_running: false,
            panicked: AtomicBool::new(false),
        }
    }

    fn record(&self, hook: &str, id: &str) {
        self.log
            .lock()
            .expect("log")
            .push((hook.to_string(), id.to_string()));
    }
}

impl TaskHost for Rec {
    fn runner(&self) -> Arc<Runner> {
        self.runner.clone()
    }

    fn admit(&self, req: &mut TaskRequest) -> Result<(), String> {
        if req.goal == "refuse" {
            return Err("refused by the test host".into());
        }
        Ok(())
    }

    fn may_apply(&self, _task_id: &str) -> Result<(), String> {
        if self.refuse_apply {
            return Err("apply refused by the test host".into());
        }
        Ok(())
    }

    fn queued(&self, task: &mut Task, _cancel: watch::Sender<bool>) {
        self.record("queued", task.task_id());
    }

    fn may_start(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        match &self.pause {
            Some(rx) => {
                let mut rx = rx.clone();
                Box::pin(async move {
                    let _ = rx.wait_for(|paused| !*paused).await;
                })
            }
            None => Box::pin(std::future::ready(())),
        }
    }

    fn running(&self, task_id: &str) {
        self.record("running", task_id);
        if self.panic_on_running && !self.panicked.swap(true, Ordering::SeqCst) {
            panic!("the test host panics on purpose");
        }
    }

    fn event(&self, task_id: &str, _event: &AgentEvent) {
        self.record("event", task_id);
    }

    fn done(&self, task_id: &str, _finished: &Finished) {
        self.record("done", task_id);
    }

    fn changed(&self, task_id: &str, _write: &WriteOutcome) {
        self.record("changed", task_id);
    }
}

fn hooks_of(log: &Log, task_id: &str) -> Vec<String> {
    log.lock()
        .expect("log")
        .iter()
        .filter(|(_, id)| id == task_id)
        .map(|(hook, _)| hook.clone())
        .collect()
}

fn count(log: &Log, hook: &str, task_id: &str) -> usize {
    hooks_of(log, task_id).iter().filter(|h| *h == hook).count()
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args([
            "-c",
            "user.name=Mandor Test",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.autocrlf=false",
            "-c",
            "init.defaultBranch=main",
        ])
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

struct Env {
    bin: tempfile::TempDir,
    _data: tempfile::TempDir,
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
        let git_dir = which::which("git")
            .expect("git on PATH for the tests")
            .parent()
            .expect("git folder")
            .to_path_buf();
        let path = std::env::join_paths([bin.path().to_path_buf(), git_dir])
            .expect("PATH")
            .to_string_lossy()
            .into_owned();
        let mut vars = vec![
            ("PATH".to_string(), path),
            (
                "MANDOR_DATA_DIR".to_string(),
                data.path().to_string_lossy().into_owned(),
            ),
            ("ANTHROPIC_API_KEY".to_string(), "sk-ant-test".to_string()),
            ("CODEX_API_KEY".to_string(), "sk-codex-test".to_string()),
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
            _data: data,
            work,
            vars,
        }
    }

    /// A repository with `src/a.txt` ("one") committed, for tasks that write.
    fn init_repo(&self) {
        let w = self.work.path();
        git(w, &["init", "-q"]);
        git(w, &["config", "core.autocrlf", "false"]);
        std::fs::create_dir_all(w.join("src")).expect("mkdir");
        std::fs::write(w.join("src").join("a.txt"), "one\n").expect("write");
        git(w, &["add", "-A"]);
        git(w, &["commit", "-q", "-m", "first"]);
    }

    fn install(&self, name: &str, fixture_file: Option<&str>, exit_code: i32, hang: bool) {
        let src = PathBuf::from(env!("CARGO_BIN_EXE_fakecli"));
        let dst = self
            .bin
            .path()
            .join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
        std::fs::copy(&src, &dst).expect("copy fakecli");
        let config = json!({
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

    /// Makes the installed fake CLI `name` write these files into its worktree.
    fn write_files(&self, name: &str, files: Value) {
        let path = self.bin.path().join(format!("{name}.fake.json"));
        let mut config: Value =
            serde_json::from_str(&std::fs::read_to_string(&path).expect("read")).expect("json");
        config["write_files"] = files;
        std::fs::write(&path, config.to_string()).expect("write config");
    }

    fn runner(&self) -> Arc<Runner> {
        Arc::new(Runner::new(HostEnv::from_pairs(self.vars.clone())))
    }

    async fn connect(
        &self,
        host: Arc<dyn TaskHost>,
    ) -> (MandorServer, RunningService<RoleClient, ()>) {
        let server = MandorServer::with_host(host, self.work.path().to_path_buf());
        let (server_io, client_io) = tokio::io::duplex(64 * 1024);
        let s = server.clone();
        tokio::spawn(async move {
            if let Ok(running) = s.serve(server_io).await {
                let _ = running.waiting().await;
            }
        });
        let client = ().serve(client_io).await.expect("client");
        (server, client)
    }
}

async fn call(
    client: &RunningService<RoleClient, ()>,
    tool: &'static str,
    args: Value,
) -> CallToolResult {
    client
        .call_tool(
            CallToolRequestParams::new(tool)
                .with_arguments(args.as_object().cloned().unwrap_or_default()),
        )
        .await
        .expect("tool call")
}

fn structured(r: &CallToolResult) -> Value {
    r.structured_content.clone().expect("structured content")
}

fn text(r: &CallToolResult) -> String {
    r.content
        .iter()
        .filter_map(|c| c.as_text().map(|t| t.text.clone()))
        .collect::<Vec<_>>()
        .join("\n")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn admit_refusing_one_fanout_task_starts_none() {
    let env = Env::new();
    env.install("codex", Some("codex/read_only_ok.jsonl"), 0, false);
    let rec = Rec::new(env.runner());
    let log = rec.log.clone();
    let (_server, client) = env.connect(Arc::new(rec)).await;
    let r = call(
        &client,
        "mandor_fanout",
        json!({ "tasks": [
            { "goal": "Review a", "kind": "review", "worker": "codex" },
            { "goal": "refuse", "kind": "review", "worker": "codex" }
        ] }),
    )
    .await;
    assert_eq!(r.is_error, Some(true), "{}", text(&r));
    assert!(
        text(&r).contains("refused by the test host"),
        "{}",
        text(&r)
    );
    assert!(
        log.lock().expect("log").is_empty(),
        "{:?}",
        log.lock().expect("log")
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn may_apply_refusal_leaves_the_changes_pending() {
    let env = Env::new();
    env.init_repo();
    env.install("codex", Some("codex/read_only_ok.jsonl"), 0, false);
    env.write_files("codex", json!({ "src/a.txt": "two\n" }));
    let runner = env.runner();
    let mut rec = Rec::new(runner.clone());
    rec.refuse_apply = true;
    let log = rec.log.clone();
    let (_server, client) = env.connect(Arc::new(rec)).await;
    let v = structured(
        &call(
            &client,
            "mandor_delegate",
            json!({ "goal": "Change a.txt", "kind": "edit", "worker": "codex",
                    "apply": "manual", "wait_secs": 60 }),
        )
        .await,
    );
    assert_eq!(v["status"], "ok", "{v}");
    let id = v["task_id"].as_str().expect("id").to_string();
    for force in [false, true] {
        let r = call(
            &client,
            "mandor_apply",
            json!({ "task_id": id, "force": force }),
        )
        .await;
        assert_eq!(r.is_error, Some(true), "{}", text(&r));
    }
    let record = runner.write_record(&id).expect("write record");
    assert!(
        matches!(record.state, ApplyState::Pending),
        "{:?}",
        record.state
    );
    assert_eq!(count(&log, "changed", &id), 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_paused_host_keeps_tasks_queued() {
    let env = Env::new();
    env.install("codex", Some("codex/read_only_ok.jsonl"), 0, false);
    let (pause_tx, pause_rx) = watch::channel(true);
    let mut rec = Rec::new(env.runner());
    rec.pause = Some(pause_rx);
    let log = rec.log.clone();
    let (_server, client) = env.connect(Arc::new(rec)).await;
    let mut ids = Vec::new();
    for _ in 0..5 {
        let v = structured(
            &call(
                &client,
                "mandor_delegate",
                json!({ "goal": "Review", "kind": "review", "worker": "codex", "wait_secs": 0 }),
            )
            .await,
        );
        ids.push(v["task_id"].as_str().expect("id").to_string());
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    for id in &ids {
        let v = structured(&call(&client, "mandor_result", json!({ "task_id": id })).await);
        assert_eq!(v["status"], "queued", "{v}");
        assert_eq!(count(&log, "running", id), 0);
    }
    let c = structured(&call(&client, "mandor_cancel", json!({ "task_id": ids[0] })).await);
    assert_eq!(c["status"], "cancelled", "{c}");
    pause_tx.send(false).expect("release");
    for id in &ids[1..] {
        let v = structured(
            &call(
                &client,
                "mandor_result",
                json!({ "task_id": id, "wait_secs": 60 }),
            )
            .await,
        );
        assert_eq!(v["status"], "ok", "{v}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_panicking_hook_ends_the_task_and_frees_its_slot() {
    let env = Env::new();
    env.install("codex", Some("codex/read_only_ok.jsonl"), 0, false);
    let mut rec = Rec::new(env.runner());
    rec.panic_on_running = true;
    let log = rec.log.clone();
    let (_server, client) = env.connect(Arc::new(rec)).await;
    let v = structured(
        &call(
            &client,
            "mandor_delegate",
            json!({ "goal": "Review", "kind": "review", "worker": "codex", "wait_secs": 60 }),
        )
        .await,
    );
    assert_eq!(v["status"], "failed", "{v}");
    let first = v["task_id"].as_str().expect("id").to_string();
    assert_eq!(count(&log, "done", &first), 1);

    let mut ids = Vec::new();
    for _ in 0..(mandor_mcp::MAX_RUNNING + 2) {
        let v = structured(
            &call(
                &client,
                "mandor_delegate",
                json!({ "goal": "Review", "kind": "review", "worker": "codex", "wait_secs": 0 }),
            )
            .await,
        );
        ids.push(v["task_id"].as_str().expect("id").to_string());
    }
    for id in &ids {
        let v = structured(
            &call(
                &client,
                "mandor_result",
                json!({ "task_id": id, "wait_secs": 60 }),
            )
            .await,
        );
        assert_eq!(v["status"], "ok", "{v}");
        assert_eq!(count(&log, "done", id), 1);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn hooks_are_called_in_order() {
    let env = Env::new();
    env.install("codex", Some("codex/read_only_ok.jsonl"), 0, false);
    let rec = Rec::new(env.runner());
    let log = rec.log.clone();
    let (_server, client) = env.connect(Arc::new(rec)).await;
    let v = structured(
        &call(
            &client,
            "mandor_delegate",
            json!({ "goal": "Review", "kind": "review", "worker": "codex", "wait_secs": 60 }),
        )
        .await,
    );
    assert_eq!(v["status"], "ok", "{v}");
    let id = v["task_id"].as_str().expect("id").to_string();
    let hooks = hooks_of(&log, &id);
    assert_eq!(count(&log, "queued", &id), 1, "{hooks:?}");
    assert_eq!(count(&log, "running", &id), 1, "{hooks:?}");
    assert_eq!(count(&log, "done", &id), 1, "{hooks:?}");
    let running = hooks.iter().position(|h| h == "running").expect("running");
    let done = hooks.iter().position(|h| h == "done").expect("done");
    assert!(hooks.iter().position(|h| h == "queued") < Some(running));
    assert!(
        hooks[running + 1..done].iter().any(|h| h == "event"),
        "{hooks:?}"
    );

    // A task that fails to prepare (a subscription that Claude Code may not use) still goes
    // through all three hooks.
    let v = structured(
        &call(
            &client,
            "mandor_delegate",
            json!({ "goal": "Review", "kind": "review", "worker": "claude",
                    "auth": "subscription", "wait_secs": 60 }),
        )
        .await,
    );
    assert_eq!(v["status"], "denied", "{v}");
    let id = v["task_id"].as_str().expect("id").to_string();
    for hook in ["queued", "running", "done"] {
        assert_eq!(
            count(&log, hook, &id),
            1,
            "{hook}: {:?}",
            hooks_of(&log, &id)
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn for_cwd_shares_tasks() {
    let env = Env::new();
    env.install("codex", Some("codex/read_only_ok.jsonl"), 0, false);
    let (server, client) = env.connect(Arc::new(Rec::new(env.runner()))).await;
    let v = structured(
        &call(
            &client,
            "mandor_delegate",
            json!({ "goal": "Review", "kind": "review", "worker": "codex", "wait_secs": 60 }),
        )
        .await,
    );
    let id = v["task_id"].as_str().expect("id").to_string();
    let other = server.for_cwd(env.work.path().to_path_buf());
    assert!(other.owns(&id));
    assert!(server.owns(&id));
    assert!(!other.owns("01JG7Q2M8Z3V5W9K4T6R1B0C2D"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_full_cli_does_not_hold_the_slots_of_another() {
    let env = Env::new();
    env.install("codex", Some("codex/read_only_ok.jsonl"), 0, true);
    env.install("claude", Some("claude/read_only_ok.jsonl"), 0, true);
    let rec = Rec::new(env.runner());
    let log = rec.log.clone();
    let (_server, client) = env.connect(Arc::new(rec)).await;
    let mut codex = Vec::new();
    for _ in 0..4 {
        let v = structured(
            &call(
                &client,
                "mandor_delegate",
                json!({ "goal": "Review", "kind": "review", "worker": "codex", "wait_secs": 0 }),
            )
            .await,
        );
        codex.push(v["task_id"].as_str().expect("id").to_string());
    }
    let v = structured(
        &call(
            &client,
            "mandor_delegate",
            json!({ "goal": "Review", "kind": "review", "worker": "claude", "wait_secs": 0 }),
        )
        .await,
    );
    let claude = v["task_id"].as_str().expect("id").to_string();
    tokio::time::sleep(Duration::from_millis(800)).await;
    // Two API-key slots per CLI: two codex tasks run, two wait; claude still starts.
    assert_eq!(
        codex
            .iter()
            .filter(|id| count(&log, "running", id) == 1)
            .count(),
        2
    );
    assert_eq!(count(&log, "running", &claude), 1);
    for id in codex.iter().chain(std::iter::once(&claude)) {
        call(&client, "mandor_cancel", json!({ "task_id": id })).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_row_left_running_by_a_dead_owner_is_answered_as_ended() {
    let env = Env::new();
    // The last runner is made before the row exists, so only the sweep on reading can end it.
    let (_server, client) = env.connect(Arc::new(Rec::new(env.runner()))).await;
    let task_id = "ORPHANTASK0000000000000001";
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_secs() as i64;
    let store = mandor_store::Store::open(&env._data.path().join("state.db")).expect("open");
    store
        .insert_task(&mandor_store::NewTask {
            task_id,
            origin: mandor_store::Origin::Mcp,
            created_at: "2026-12-24T00:00:00Z",
            created_unix: now,
            kind: mandor_core::TaskKind::Review,
            cli: mandor_core::CliId::Codex,
            model: None,
            auth_mode: mandor_core::AuthMode::ApiKey,
            cwd: "",
            goal: "Review",
            run_dir: "",
            owner_pid: 4_000_001,
            timeout_ms: 900_000,
        })
        .expect("insert");
    store
        .set_running(task_id, "2026-12-24T00:00:01Z")
        .expect("running");
    drop(store);

    let v = structured(&call(&client, "mandor_result", json!({ "task_id": task_id })).await);
    assert_ne!(v["status"], "running", "{v}");
    assert_eq!(v["done"], true, "{v}");
    assert!(
        v["error"].as_str().is_some_and(|e| e.contains("orphaned")),
        "{v}"
    );
}
