//! Commands the window calls with `invoke`. They return plain JSON-friendly data and
//! never secrets: worker detection checks that a key variable is set, never its value.

use mandor_adapters::HostEnv;
use mandor_core::policy::POLICY_CHECKED_ON;
use mandor_runner::{Runner, WorkersReport};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub(crate) struct AppInfo {
    version: &'static str,
    /// Mandor's data folder, shared with the `mandor` CLI.
    data_dir: Option<String>,
    policy_checked_on: String,
    /// Why `state.db` is not in use, if it is not.
    store_warning: Option<String>,
}

#[tauri::command]
pub(crate) fn app_info() -> AppInfo {
    let runner = Runner::new(HostEnv::from_process());
    AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        data_dir: runner.data_dir().map(|p| p.to_string_lossy().into_owned()),
        policy_checked_on: POLICY_CHECKED_ON.to_string(),
        store_warning: runner.store_warning().map(str::to_string),
    }
}

/// Which worker CLIs are installed and which login modes the ToS table allows. It runs
/// on a blocking thread because it searches PATH and opens `state.db`.
#[tauri::command]
pub(crate) async fn workers_report() -> Result<WorkersReport, String> {
    tauri::async_runtime::spawn_blocking(|| Runner::new(HostEnv::from_process()).workers_report())
        .await
        .map_err(|e| e.to_string())
}
