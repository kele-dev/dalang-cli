//! What a `MandorServer` asks of the app that runs it, and what it tells that app.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use mandor_core::{AgentEvent, WriteOutcome};
use mandor_runner::{Finished, Runner, Task, TaskRequest};
use tokio::sync::watch;

/// Runs the tasks of a `MandorServer` and is told about them.
pub trait TaskHost: Send + Sync + 'static {
    fn runner(&self) -> Arc<Runner>;
    /// Checks a request and may tighten it. `Err` is shown to the caller.
    fn admit(&self, _req: &mut TaskRequest) -> Result<(), String> {
        Ok(())
    }
    fn may_apply(&self, _task_id: &str) -> Result<(), String> {
        Ok(())
    }
    /// Prepared and waiting for a slot. The host may call `task.live_input()` here.
    fn queued(&self, _task: &mut Task, _cancel: watch::Sender<bool>) {}
    /// Resolves when the queue is not paused.
    fn may_start(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(std::future::ready(()))
    }
    fn running(&self, _task_id: &str) {}
    fn event(&self, _task_id: &str, _event: &AgentEvent) {}
    fn done(&self, _task_id: &str, _finished: &Finished) {}
    /// Apply or discard changed the task's record.
    fn changed(&self, _task_id: &str, _write: &WriteOutcome) {}
}

/// The host of `MandorServer::new`: runs tasks with the given runner and no hooks.
pub(crate) struct LocalHost(pub(crate) Arc<Runner>);

impl TaskHost for LocalHost {
    fn runner(&self) -> Arc<Runner> {
        self.0.clone()
    }
}
