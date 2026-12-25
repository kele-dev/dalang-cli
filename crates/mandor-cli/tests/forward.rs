#![cfg(windows)]
//! `mandor mcp` as a real process over stdio, with a real app pipe (A7): a delegate is
//! forwarded to the running app, never forwarded inside a worker or in CI, and runs here
//! when no app answers.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mandor_adapters::HostEnv;
use mandor_mcp::pipe::{self, Descriptor};
use mandor_mcp::{MandorServer, TaskHost, TeamAgent};
use mandor_runner::{Finished, RUNS_DIR, Runner, Task};
use serde_json::{Value, json};
use tokio::sync::watch;

/// (hook name, task id), in the order the hooks ran.
type Log = Arc<Mutex<Vec<(String, String)>>>;

/// Records the calls the app's host sees.
struct Rec {
    runner: Arc<Runner>,
    log: Log,
}

impl TaskHost for Rec {
    fn runner(&self) -> Arc<Runner> {
        self.runner.clone()
    }

    fn queued(&self, task: &mut Task, _cancel: watch::Sender<bool>, _agent: Option<&TeamAgent>) {
        self.log
            .lock()
            .expect("log")
            .push(("queued".to_string(), task.task_id().to_string()));
    }

    fn done(&self, task_id: &str, _finished: &Finished) {
        self.log
            .lock()
            .expect("log")
            .push(("done".to_string(), task_id.to_string()));
    }
}

fn queued_ids(log: &Log) -> Vec<String> {
    log.lock()
        .expect("log")
        .iter()
        .filter(|(hook, _)| hook == "queued")
        .map(|(_, id)| id.clone())
        .collect()
}

/// A runner whose worker PATH is empty, in its own data folder.
fn runner(data: &Path) -> Arc<Runner> {
    Arc::new(Runner::new(HostEnv::from_pairs(vec![
        ("PATH".to_string(), String::new()),
        (
            "MANDOR_DATA_DIR".to_string(),
            data.to_string_lossy().into_owned(),
        ),
    ])))
}

/// Binds the app's pipe in `data` and serves `host` on it. Needs a running runtime.
fn serve_app(rt: &tokio::runtime::Runtime, data: &Path, work: &Path, host: Arc<Rec>) {
    let descriptor = Descriptor::generate().expect("descriptor");
    descriptor.write(data).expect("write descriptor");
    let listener = pipe::bind(descriptor).expect("bind the app pipe");
    let server = MandorServer::with_host(host, work.to_path_buf());
    rt.spawn(pipe::serve(listener, server));
}

/// A running `mandor mcp` child with the MCP handshake done.
struct Mcp {
    child: Child,
    stdin: ChildStdin,
    lines: Receiver<String>,
}

impl Mcp {
    /// Starts `mandor mcp` on `data` with the worker PATH empty, CI variables removed and
    /// `extra` added.
    fn start(data: &Path, extra: &[(&str, &str)]) -> Self {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_mandor"));
        cmd.arg("mcp")
            .env("MANDOR_DATA_DIR", data)
            .env("PATH", "")
            .env_remove("CI")
            .env_remove("GITHUB_ACTIONS")
            .env_remove("MANDOR_DEPTH")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        for (name, value) in extra {
            cmd.env(name, value);
        }
        let mut child = cmd.spawn().expect("spawn mandor mcp");
        let stdin = child.stdin.take().expect("stdin");
        let stdout = child.stdout.take().expect("stdout");
        let (tx, lines) = channel::<String>();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        let mut mcp = Self {
            child,
            stdin,
            lines,
        };
        mcp.send(json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": { "protocolVersion": "2025-06-18", "capabilities": {},
                        "clientInfo": { "name": "test", "version": "1" } }
        }));
        let init = mcp.wait_for(1);
        assert_eq!(init["result"]["serverInfo"]["name"], "mandor", "{init}");
        mcp.send(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        mcp
    }

    fn send(&mut self, v: Value) {
        writeln!(self.stdin, "{v}").expect("write");
        self.stdin.flush().expect("flush");
    }

    fn wait_for(&self, id: u64) -> Value {
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let line = self
                .lines
                .recv_timeout(left)
                .expect("no answer from mandor mcp");
            let v: Value = serde_json::from_str(&line).expect("json line");
            if v["id"] == id {
                return v;
            }
        }
    }

    /// One `mandor_delegate` call of an explore task; returns the tool result.
    fn delegate(&mut self, id: u64) -> Value {
        self.send(json!({
            "jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": {
                "name": "mandor_delegate",
                "arguments": {
                    "goal": "look around", "kind": "explore",
                    "worker": "claude", "wait_secs": 10
                }
            }
        }));
        let v = self.wait_for(id);
        assert!(v.get("error").is_none(), "{v}");
        v["result"].clone()
    }
}

impl Drop for Mcp {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn the_binary_forwards_to_the_app() {
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    let _guard = rt.enter();
    let data = tempfile::tempdir().expect("tempdir");
    let app_data = tempfile::tempdir().expect("tempdir");
    let work = tempfile::tempdir().expect("tempdir");
    let log = Log::default();
    serve_app(
        &rt,
        data.path(),
        work.path(),
        Arc::new(Rec {
            runner: runner(app_data.path()),
            log: log.clone(),
        }),
    );

    let mut mcp = Mcp::start(data.path(), &[]);
    let result = mcp.delegate(2);

    assert!(result.get("isError") != Some(&json!(true)), "{result}");
    let task_id = result["structuredContent"]["task_id"]
        .as_str()
        .expect("task_id in the answer");
    assert!(
        queued_ids(&log).iter().any(|id| id == task_id),
        "the app's host did not queue {task_id}: {:?}",
        log.lock().expect("log")
    );
}

#[test]
fn a_worker_or_ci_never_forwards() {
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    let _guard = rt.enter();
    let data = tempfile::tempdir().expect("tempdir");
    let app_data = tempfile::tempdir().expect("tempdir");
    let work = tempfile::tempdir().expect("tempdir");
    let log = Log::default();
    serve_app(
        &rt,
        data.path(),
        work.path(),
        Arc::new(Rec {
            runner: runner(app_data.path()),
            log: log.clone(),
        }),
    );

    for extra in [
        [("MANDOR_DEPTH", "1")],
        [("CI", "1")],
        [("GITHUB_ACTIONS", "true")],
    ] {
        let mut mcp = Mcp::start(data.path(), &extra);
        let result = mcp.delegate(2);
        assert!(
            result.get("isError") != Some(&json!(true)),
            "{extra:?} {result}"
        );
        assert!(
            log.lock().expect("log").is_empty(),
            "{extra:?} reached the app's host"
        );
    }
}

#[test]
fn without_the_app_the_binary_runs_the_task_itself() {
    let data = tempfile::tempdir().expect("tempdir");
    // A descriptor for a pipe that nobody serves.
    Descriptor::generate()
        .expect("descriptor")
        .write(data.path())
        .expect("write descriptor");

    let mut mcp = Mcp::start(data.path(), &[]);
    let result = mcp.delegate(2);

    assert!(result.get("structuredContent").is_some(), "{result}");
    let runs = data.path().join(RUNS_DIR);
    let count = std::fs::read_dir(&runs).map(|d| d.count()).unwrap_or(0);
    assert!(count > 0, "no run folder under {}", runs.display());
}
