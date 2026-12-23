//! `Runner::execute_observed`: the desktop app shows a task live from these events.

use std::path::PathBuf;

use mandor_adapters::HostEnv;
use mandor_core::{AgentEvent, AuthMode, CliId, RunStatus, TaskKind, Timeouts};
use mandor_runner::{Runner, TaskRequest};
use mandor_store::Origin;
use serde_json::json;

fn fixture(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(path)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn events_reach_the_observer_and_the_result() {
    let bin = tempfile::tempdir().expect("tempdir");
    let data = tempfile::tempdir().expect("tempdir");
    let work = tempfile::tempdir().expect("tempdir");

    let dst = bin
        .path()
        .join(format!("codex{}", std::env::consts::EXE_SUFFIX));
    std::fs::copy(env!("CARGO_BIN_EXE_fakecli"), &dst).expect("copy fakecli");
    let config = json!({
        "fixture": fixture("codex/read_only_ok.jsonl").to_string_lossy(),
        "exit_code": 0,
        "hang": false,
    });
    std::fs::write(bin.path().join("codex.fake.json"), config.to_string()).expect("config");

    let mut vars = vec![
        (
            "PATH".to_string(),
            bin.path().to_string_lossy().into_owned(),
        ),
        (
            "MANDOR_DATA_DIR".to_string(),
            data.path().to_string_lossy().into_owned(),
        ),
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
    let runner = Runner::new(HostEnv::from_pairs(vars));

    let task = runner.prepare(TaskRequest {
        goal: "Review the README".into(),
        kind: TaskKind::Review,
        cli: CliId::Codex,
        model: None,
        auth: AuthMode::ApiKey,
        cwd: Some(work.path().to_path_buf()),
        timeouts: Timeouts::default(),
        origin: Origin::App,
        allow_experimental: false,
        scope: vec![],
        accept: None,
        apply: mandor_core::ApplyMode::Auto,
    });
    let id = task.task_id().to_string();

    let mut seen = Vec::new();
    let fin = runner
        .execute_observed(task, std::future::pending(), |e| seen.push(e.clone()))
        .await;

    assert_eq!(fin.result.status, RunStatus::Ok, "{:?}", fin.result.error);
    assert!(!seen.is_empty());
    assert!(
        seen.iter().any(|e| matches!(e, AgentEvent::Final { .. }))
            || seen.iter().any(|e| matches!(e, AgentEvent::Message { .. })),
        "{seen:?}"
    );
    assert_eq!(runner.task_row(&id).expect("row").origin, "app");
}
