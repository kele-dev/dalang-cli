#![cfg(windows)]
//! The app pipe on a real named pipe (A15), client side: a `ForwardServer` over a duplex
//! runs its delegates locally while the app's pipe is full, and forwards again once a
//! connection is free.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use mandor_adapters::HostEnv;
use mandor_core::{AgentEvent, WriteOutcome};
use mandor_mcp::forward::{Connector, Dial, ForwardServer, PipeStream};
use mandor_mcp::pipe::{self, Descriptor};
use mandor_mcp::{MandorServer, TaskHost, TeamAgent};
use mandor_runner::{Finished, Runner, Task};
use rmcp::ServiceExt;
use rmcp::model::{CallToolRequestParams, CallToolResult};
use rmcp::service::{RoleClient, RunningService};
use serde_json::{Value, json};
use tokio::sync::watch;

/// (hook name, task id), in the order the hooks ran.
type Log = Arc<Mutex<Vec<(String, String)>>>;

/// Records the `queued` hook of every task it is given.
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

    fn event(&self, _task_id: &str, _event: &AgentEvent) {}

    fn changed(&self, _task_id: &str, _write: &WriteOutcome) {}
}

fn runner(data: &std::path::Path) -> Arc<Runner> {
    Arc::new(Runner::new(HostEnv::from_pairs(vec![
        ("PATH".to_string(), String::new()),
        (
            "MANDOR_DATA_DIR".to_string(),
            data.to_string_lossy().into_owned(),
        ),
    ])))
}

fn queued(log: &Log) -> usize {
    log.lock()
        .expect("log")
        .iter()
        .filter(|(hook, _)| hook == "queued")
        .count()
}

/// The call used by every check: one explore task, answered after at most one second.
fn delegate_args() -> Value {
    json!({ "goal": "look around", "kind": "explore", "worker": "claude", "wait_secs": 1 })
}

async fn call(client: &RunningService<RoleClient, ()>) -> CallToolResult {
    client
        .call_tool(
            CallToolRequestParams::new("mandor_delegate")
                .with_arguments(delegate_args().as_object().cloned().unwrap_or_default()),
        )
        .await
        .expect("tool call")
}

/// A `ForwardServer` on a duplex, as `mandor mcp` serves it on stdio.
async fn client_of(forward: ForwardServer) -> RunningService<RoleClient, ()> {
    let (client_io, server_io) = tokio::io::duplex(64 * 1024);
    tokio::spawn(async move {
        if let Ok(running) = forward.serve(server_io).await {
            let _ = running.waiting().await;
        }
    });
    ().serve(client_io).await.expect("client")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_full_app_pipe_runs_the_call_locally_and_frees_up_again() {
    let data = tempfile::tempdir().expect("tempdir");
    let app_data = tempfile::tempdir().expect("tempdir");
    let local_data = tempfile::tempdir().expect("tempdir");
    let work = tempfile::tempdir().expect("tempdir");
    let app_log = Log::default();
    let local_log = Log::default();

    // The app: a real pipe in `data`, served with a recording host.
    let descriptor = Descriptor::generate().expect("descriptor");
    descriptor.write(data.path()).expect("write descriptor");
    let listener = pipe::bind(descriptor).expect("bind");
    let app = MandorServer::with_host(
        Arc::new(Rec {
            runner: runner(app_data.path()),
            log: app_log.clone(),
        }),
        work.path().to_path_buf(),
    );
    tokio::spawn(pipe::serve(listener, app));

    // Thirty-two connections fill the pipe; each one is past its handshake.
    let mut held = Vec::new();
    for _ in 0..32 {
        held.push(
            pipe::connect(data.path(), work.path())
                .await
                .expect("connect while the pipe has room"),
        );
    }

    // The forwarding server: its connector is the real pipe, its local host is `local_log`.
    let connector: Connector = {
        let (data, cwd): (PathBuf, PathBuf) =
            (data.path().to_path_buf(), work.path().to_path_buf());
        Arc::new(move || -> Dial {
            let (data, cwd) = (data.clone(), cwd.clone());
            Box::pin(async move {
                let client = pipe::connect(&data, &cwd).await?;
                let stream: Box<dyn PipeStream> = Box::new(client);
                Ok(stream)
            })
        })
    };
    let local = MandorServer::with_host(
        Arc::new(Rec {
            runner: runner(local_data.path()),
            log: local_log.clone(),
        }),
        work.path().to_path_buf(),
    );
    let forward = ForwardServer::new(local, connector);
    let client = client_of(forward).await;

    let result = call(&client).await;
    assert!(result.structured_content.is_some(), "{result:?}");
    assert_eq!(queued(&local_log), 1, "the local host did not run the call");
    assert_eq!(
        queued(&app_log),
        0,
        "the app's host saw a call with a full pipe"
    );

    // Free the pipe; a new call must reach the app within a bounded number of tries.
    drop(held);
    let mut reached = false;
    for _ in 0..50 {
        call(&client).await;
        if queued(&app_log) > 0 {
            reached = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(reached, "no call reached the app after the pipe was freed");
}

#[test]
fn a_descriptor_with_another_pipe_path_reads_as_none() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Descriptor::generate().unwrap();
    d.write(dir.path()).unwrap();
    assert!(Descriptor::read(dir.path()).is_some());
    d.pipe = r"\\.\pipe\other-app".to_string();
    d.write(dir.path()).unwrap();
    assert!(Descriptor::read(dir.path()).is_none());
}
