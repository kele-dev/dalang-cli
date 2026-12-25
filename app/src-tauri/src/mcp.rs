//! The app side of `mandor mcp`: the app serves the same MCP tools over the named pipe, so
//! tasks the CLI hands to the app run here, in the window, under the folder's rules.

use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::{Arc, OnceLock};

use mandor_core::spec::TaskSpec;
use mandor_core::{AgentEvent, WriteOutcome, tr};
use mandor_mcp::TaskHost;
use mandor_mcp::pipe::Descriptor;
use mandor_runner::{Finished, Runner, Task, TaskRequest};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::watch;

use crate::config::Project;
use crate::engine::{Engine, Phase, TaskInfo};
use crate::{AppState, rules};

/// Event that tells the window a task's record changed (apply or discard).
pub(crate) const EVENT_CHANGE: &str = "mandor://change";

/// The pipe of this app run: the descriptor while it is served, and why it is not, if not.
#[derive(Debug, Default)]
pub(crate) struct PipeState {
    descriptor: OnceLock<Descriptor>,
    /// Why the pipe could not start: the error alone, so that the line around it follows
    /// the language chosen later.
    failure: OnceLock<String>,
}

impl PipeState {
    /// The line the window shows when the pipe could not start.
    pub fn warning(&self) -> Option<String> {
        self.failure.get().map(|e| {
            tr!(
                "Tasks from the main CLI cannot show in this window ({e}); mandor mcp still works on its own",
                "Tugas dari CLI utama tidak bisa tampil di jendela ini ({e}); mandor mcp tetap jalan sendiri"
            )
        })
    }

    /// Deletes the descriptor file, so `mandor mcp` stops finding this app.
    pub fn remove_descriptor(&self, data_dir: &Path) {
        if let Some(d) = self.descriptor.get() {
            d.remove(data_dir);
        }
    }

    fn keep(&self, d: Descriptor) {
        let _ = self.descriptor.set(d);
    }

    pub(crate) fn fail(&self, error: String) {
        let _ = self.failure.set(error);
    }
}

/// The host of the pipe's `MandorServer`: its tasks run in the app and show in the window.
#[derive(Debug)]
struct AppHost {
    app: AppHandle,
    engine: Arc<Engine>,
}

/// The projects as stored, copied out so the config lock is not held while the rules
/// canonicalize paths or the hooks emit.
fn project_list(app: &AppHandle) -> Vec<Project> {
    app.state::<AppState>().config().projects.clone()
}

impl TaskHost for AppHost {
    fn runner(&self) -> Arc<Runner> {
        self.engine.runner()
    }

    fn admit(&self, req: &mut TaskRequest) -> Result<(), String> {
        if self.engine.is_closing() {
            return Err("the Mandor app is closing; try again in a moment".into());
        }
        rules::admit(&project_list(&self.app), req).map(|_| ())
    }

    fn may_apply(&self, task_id: &str) -> Result<(), String> {
        let outcome = self.engine.runner().write_record(task_id);
        rules::may_apply(&project_list(&self.app), outcome.as_ref())
    }

    fn queued(&self, task: &mut Task, cancel: watch::Sender<bool>) {
        let input = task.live_input();
        let spec = task.spec();
        let folder = rules::folder_rules(&project_list(&self.app), Path::new(&spec.cwd));
        let project = folder.project.unwrap_or_else(|| spec.cwd.clone());
        let info = task_info(spec, project);
        self.engine.begin(&self.app, &info, cancel, input);
    }

    fn may_start(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(self.engine.wait_unpaused())
    }

    fn running(&self, task_id: &str) {
        self.engine.mark_running(&self.app, task_id);
    }

    fn event(&self, task_id: &str, event: &AgentEvent) {
        self.engine.step(&self.app, task_id, event);
    }

    fn done(&self, task_id: &str, finished: &Finished) {
        self.engine.finish(&self.app, task_id, &finished.result);
    }

    fn changed(&self, task_id: &str, write: &WriteOutcome) {
        let _ = self.app.emit(EVENT_CHANGE, ChangeEvent { task_id, write });
    }
}

#[derive(Debug, Clone, Serialize)]
struct ChangeEvent<'a> {
    task_id: &'a str,
    write: &'a WriteOutcome,
}

/// What the window shows for a task that came from the CLI. `project` is the folder's
/// owner as stored, or the folder itself.
pub(crate) fn task_info(spec: &TaskSpec, project: String) -> TaskInfo {
    let writes = !spec.kind.is_read_only();
    TaskInfo {
        task_id: spec.task_id.clone(),
        project,
        team_id: String::new(),
        agent: spec.cli.as_str().to_string(),
        cli: spec.cli.as_str().to_string(),
        cli_name: spec.cli.display_name(),
        auth: spec.auth.as_str().to_string(),
        model: spec.model.clone(),
        kind: spec.kind.as_str().to_string(),
        goal: spec.goal.clone(),
        scope: spec.scope.clone(),
        apply: writes.then(|| spec.apply.as_str()),
        accept: spec.accept.clone(),
        phase: Phase::Queued,
        result: None,
        origin: "mcp",
    }
}

/// Starts the pipe `mandor mcp` connects to. Without a data folder, or outside Windows, it
/// does nothing. When it cannot start, the app runs on and the window gets a warning.
#[cfg(windows)]
pub(crate) fn start(app: &AppHandle) {
    let state = app.state::<AppState>();
    let Some(data_dir) = state.data_dir.clone() else {
        return;
    };
    let host = AppHost {
        app: app.clone(),
        engine: state.engine.clone(),
    };
    let server = mandor_mcp::MandorServer::with_host(Arc::new(host), data_dir.clone());
    let listener = mandor_mcp::pipe::Descriptor::generate().and_then(|d| {
        let listener = tauri::async_runtime::block_on(async { mandor_mcp::pipe::bind(d.clone()) })?;
        d.write(&data_dir)?;
        state.pipe.keep(d);
        Ok(listener)
    });
    match listener {
        Ok(listener) => {
            tauri::async_runtime::spawn(mandor_mcp::pipe::serve(listener, server));
        }
        Err(e) => state.pipe.fail(e.to_string()),
    }
}

#[cfg(not(windows))]
pub(crate) fn start(_app: &AppHandle) {}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use mandor_core::spec::test_spec;
    use mandor_core::{ApplyMode, CliId, TaskKind};

    #[test]
    fn edit_task_info_carries_apply_scope_accept_origin_and_agent() {
        let mut spec = test_spec(CliId::Claude, TaskKind::Edit);
        spec.scope = vec!["src".into()];
        spec.accept = Some("cargo test".into());
        spec.apply = ApplyMode::Manual;
        let info = task_info(&spec, "C:\\repo".into());
        assert_eq!(info.apply, Some(ApplyMode::Manual.as_str()));
        assert_eq!(info.scope, vec!["src".to_string()]);
        assert_eq!(info.accept.as_deref(), Some("cargo test"));
        assert_eq!(info.origin, "mcp");
        assert_eq!(info.agent, "claude");
        assert_eq!(info.team_id, "");
        assert_eq!(info.project, "C:\\repo");
    }

    #[test]
    fn review_task_info_has_no_apply() {
        let spec = test_spec(CliId::Codex, TaskKind::Review);
        let info = task_info(&spec, "C:\\repo".into());
        assert_eq!(info.apply, None);
        assert_eq!(info.agent, "codex");
    }
}
