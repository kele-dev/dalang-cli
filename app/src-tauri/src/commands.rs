//! Commands the window calls with `invoke`. They return plain JSON-friendly data and
//! never secrets: worker detection checks that a key variable is set or a key is
//! stored, never its value, and no command returns a key.

use std::path::PathBuf;
use std::sync::Arc;

use mandor_core::CliId;
use mandor_core::WorkerResult;
use mandor_core::policy::POLICY_CHECKED_ON;
use mandor_core::team::{self, Team, TeamIssue, Template};
use mandor_core::write::WriteOutcome;
use mandor_runner::Action;
use mandor_runner::WorkersReport;
use serde::Serialize;
use tauri::{AppHandle, State};

use crate::AppState;
use crate::config::{self, Project, Settings, WriteMode};
use crate::detect::{self, Detection};
use crate::engine::{self, Counts, TaskInfo, WriteOptions};
use crate::keys::{self, KeyStatus};

#[derive(Debug, Serialize)]
pub(crate) struct AppInfo {
    version: &'static str,
    /// Mandor's data folder, shared with the `mandor` CLI.
    data_dir: Option<String>,
    policy_checked_on: String,
    /// Why `state.db` or `app.json` is not in use, if it is not.
    warnings: Vec<String>,
    settings: Settings,
    /// Whether API keys can be stored in Credential Manager on this system.
    key_store: bool,
}

#[tauri::command]
pub(crate) fn app_info(state: State<'_, AppState>) -> AppInfo {
    let runner = state.engine.runner();
    let mut warnings: Vec<String> = runner
        .store_warning()
        .map(str::to_string)
        .into_iter()
        .collect();
    warnings.extend(state.config_warning.clone());
    AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        data_dir: runner.data_dir().map(|p| p.to_string_lossy().into_owned()),
        policy_checked_on: POLICY_CHECKED_ON.to_string(),
        warnings,
        settings: state.config().settings.clone(),
        key_store: keys::supported(),
    }
}

/// Which worker CLIs are installed and which login modes the ToS table allows. It runs
/// on a blocking thread because it searches PATH and opens `state.db`.
#[tauri::command]
pub(crate) async fn workers_report(state: State<'_, AppState>) -> Result<WorkersReport, String> {
    let runner = state.engine.runner();
    tauri::async_runtime::spawn_blocking(move || runner.workers_report())
        .await
        .map_err(|e| e.to_string())
}

/// The first-run check: the workers report plus versions and saved-login hints.
#[tauri::command]
pub(crate) async fn detect(state: State<'_, AppState>) -> Result<Detection, String> {
    let runner = state.engine.runner();
    Ok(detect::detect(&runner).await)
}

#[tauri::command]
pub(crate) fn save_settings(
    state: State<'_, AppState>,
    settings: Settings,
) -> Result<Settings, String> {
    let experimental_changed;
    {
        let mut c = state.config_mut();
        experimental_changed = c.settings.experimental != settings.experimental
            || c.settings.codex_app_server != settings.codex_app_server;
        c.settings = settings;
        state.save(&c)?;
    }
    let settings = state.config().settings.clone();
    if experimental_changed {
        state.engine.reload(&settings);
    }
    Ok(settings)
}

// ---- Tim ----

#[derive(Debug, Serialize)]
pub(crate) struct TeamsView {
    teams: Vec<Team>,
    templates: Vec<Template>,
    /// The `@` names of each Tim's helpers, by Tim id.
    mentions: Vec<(String, Vec<String>)>,
}

#[tauri::command]
pub(crate) fn list_teams(state: State<'_, AppState>) -> TeamsView {
    let teams = state.config().teams.clone();
    let mentions = teams
        .iter()
        .map(|t| (t.id.clone(), team::helper_mentions(t)))
        .collect();
    TeamsView {
        teams,
        templates: team::templates(),
        mentions,
    }
}

/// Checks a Tim against the ToS table without saving it.
#[tauri::command]
pub(crate) fn check_team(state: State<'_, AppState>, team: Team) -> Vec<TeamIssue> {
    team::check_team(&team, engine::policy_ctx(&state.engine.runner()))
}

/// Saves a Tim when it passes the checks; returns the saved Tim (with its id).
#[tauri::command]
pub(crate) fn save_team(state: State<'_, AppState>, mut team: Team) -> Result<Team, String> {
    team.schema = team::TEAM_SCHEMA.into();
    team.name = team.name.trim().to_string();
    for h in &mut team.helpers {
        h.agent.model = clean_model(h.agent.model.take());
    }
    team.main.model = clean_model(team.main.model.take());
    let issues = team::check_team(&team, engine::policy_ctx(&state.engine.runner()));
    if !team::is_valid(&issues) {
        let first = issues
            .iter()
            .find(|i| i.severity == team::Severity::Error)
            .map(|i| i.message.clone())
            .unwrap_or_default();
        return Err(format!("Tim belum bisa disimpan: {first}"));
    }
    if team.id.is_empty() {
        team.id = config::new_team_id();
    }
    let mut c = state.config_mut();
    c.upsert_team(team.clone());
    state.save(&c)?;
    Ok(team)
}

#[tauri::command]
pub(crate) fn delete_team(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let mut c = state.config_mut();
    c.delete_team(&id);
    state.save(&c)
}

fn clean_model(m: Option<String>) -> Option<String> {
    m.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

// ---- Project folders ----

#[tauri::command]
pub(crate) fn list_projects(state: State<'_, AppState>) -> Vec<Project> {
    state.config().projects.clone()
}

/// Opens (or adds) a project folder and returns it with the Tim it used last.
#[tauri::command]
pub(crate) fn open_project(state: State<'_, AppState>, path: String) -> Result<Project, String> {
    let folder = config::canonical_folder(&path)?;
    let mut c = state.config_mut();
    let p = c
        .touch_project(&folder.to_string_lossy(), now_unix())
        .clone();
    state.save(&c)?;
    Ok(p)
}

#[tauri::command]
pub(crate) fn set_project_team(
    state: State<'_, AppState>,
    path: String,
    team_id: Option<String>,
) -> Result<(), String> {
    let mut c = state.config_mut();
    if let Some(id) = &team_id
        && c.team(id).is_none()
    {
        return Err("Tim itu sudah tidak ada".into());
    }
    c.set_project_team(&path, team_id);
    state.save(&c)
}

#[tauri::command]
pub(crate) fn forget_project(state: State<'_, AppState>, path: String) -> Result<(), String> {
    let mut c = state.config_mut();
    c.forget_project(&path);
    state.save(&c)
}

// ---- Tasks ----

/// Sends `goal` to the agent `@mention` of the project's Tim.
#[tauri::command]
pub(crate) fn start_task(
    app: AppHandle,
    state: State<'_, AppState>,
    project: String,
    mention: String,
    goal: String,
    scope: Option<Vec<String>>,
) -> Result<TaskInfo, String> {
    let (team, write) = {
        let c = state.config();
        let p = c
            .projects
            .iter()
            .find(|p| p.path == project)
            .ok_or("Buka folder proyeknya dulu")?;
        let team_id = p
            .team_id
            .clone()
            .ok_or("Folder ini belum punya Tim. Pilih atau susun Tim dulu")?;
        let team = c
            .team(&team_id)
            .cloned()
            .ok_or("Tim folder ini sudah dihapus")?;
        let write = WriteOptions {
            mode: p.write_mode,
            accept: p.accept.clone(),
            scope: scope.unwrap_or_default(),
        };
        (team, write)
    };
    state
        .engine
        .submit(&app, PathBuf::from(project), &team, &mention, goal, write)
}

/// Sets the write mode (Shift+Tab) and the check command (`/cek`) of a folder.
#[tauri::command]
pub(crate) fn set_project_write(
    state: State<'_, AppState>,
    path: String,
    mode: WriteMode,
    accept: Option<String>,
) -> Result<Project, String> {
    let mut c = state.config_mut();
    c.set_project_write(&path, mode, accept)?;
    state.save(&c)?;
    c.project(&path)
        .cloned()
        .ok_or_else(|| "folder hilang".into())
}

/// Largest patch sent to the window, in bytes; a bigger one is cut with a note.
const MAX_PATCH_BYTES: usize = 512 * 1024;

#[derive(Debug, Serialize)]
pub(crate) struct ChangesView {
    task_id: String,
    write: WriteOutcome,
    /// The git patch, cut at 512 KB.
    patch: String,
    patch_cut: bool,
}

/// The changes of a task that wrote, with its patch for the diff view.
#[tauri::command]
pub(crate) async fn task_changes(
    state: State<'_, AppState>,
    task_id: String,
) -> Result<Option<ChangesView>, String> {
    let runner = state.engine.runner();
    tauri::async_runtime::spawn_blocking(move || {
        let write = runner.write_record(&task_id)?;
        let mut patch = runner.patch_text(&task_id).unwrap_or_default();
        let patch_cut = patch.len() > MAX_PATCH_BYTES;
        if patch_cut {
            let mut end = MAX_PATCH_BYTES;
            while !patch.is_char_boundary(end) {
                end -= 1;
            }
            patch.truncate(end);
        }
        Some(ChangesView {
            task_id,
            write,
            patch,
            patch_cut,
        })
    })
    .await
    .map_err(|e| e.to_string())
}

/// The change records of several tasks (for the undo list), newest first.
#[tauri::command]
pub(crate) async fn changes_for(
    state: State<'_, AppState>,
    task_ids: Vec<String>,
) -> Result<Vec<(String, WriteOutcome)>, String> {
    let runner = state.engine.runner();
    tauri::async_runtime::spawn_blocking(move || {
        let mut out: Vec<(String, WriteOutcome)> = task_ids
            .into_iter()
            .take(200)
            .filter_map(|id| runner.write_record(&id).map(|w| (id, w)))
            .collect();
        out.sort_by(|a, b| b.0.cmp(&a.0));
        out
    })
    .await
    .map_err(|e| e.to_string())
}

/// Terapkan, Buang or Undo on a task's changes. `action` is `apply`, `apply_force`,
/// `undo` or `discard`.
#[tauri::command]
pub(crate) async fn change_action(
    state: State<'_, AppState>,
    task_id: String,
    action: String,
) -> Result<WriteOutcome, String> {
    let action = match action.as_str() {
        "apply" => Action::Apply { force: false },
        "apply_force" => Action::Apply { force: true },
        "undo" => Action::Undo,
        "discard" => Action::Discard,
        other => return Err(format!("aksi {other} tidak dikenal")),
    };
    if state
        .engine
        .live_tasks()
        .iter()
        .any(|t| t.task_id == task_id)
    {
        return Err("Tugas ini masih berjalan".into());
    }
    let runner = state.engine.runner();
    runner
        .act_on_changes(&task_id, action)
        .await
        .map_err(|e| crate::engine::explain_change_error(&e))
}

#[tauri::command]
pub(crate) fn cancel_task(state: State<'_, AppState>, task_id: String) -> bool {
    state.engine.cancel(&task_id)
}

#[tauri::command]
pub(crate) fn answer_approval(
    state: State<'_, AppState>,
    task_id: String,
    approval_id: String,
    decision: mandor_core::ApprovalDecision,
) -> bool {
    state.engine.answer_approval(
        &task_id,
        mandor_core::ApprovalAnswer {
            approval_id,
            decision,
        },
    )
}

#[tauri::command]
pub(crate) async fn steer_task(
    state: State<'_, AppState>,
    task_id: String,
    text: String,
) -> Result<bool, String> {
    let text = text.trim().to_string();
    if text.is_empty() {
        return Ok(false);
    }
    Ok(state.engine.steer(&task_id, text).await)
}

#[tauri::command]
pub(crate) fn live_tasks(state: State<'_, AppState>) -> Vec<TaskInfo> {
    state.engine.live_tasks()
}

#[tauri::command]
pub(crate) fn counts(state: State<'_, AppState>) -> Counts {
    state.engine.counts()
}

#[tauri::command]
pub(crate) fn set_paused(app: AppHandle, state: State<'_, AppState>, paused: bool) {
    state.engine.set_paused(&app, paused);
}

#[derive(Debug, Serialize)]
pub(crate) struct Snapshot {
    task_id: String,
    state: String,
    result: Option<WorkerResult>,
}

/// The state and result of earlier tasks, for a conversation reopened later.
#[tauri::command]
pub(crate) async fn task_snapshots(
    state: State<'_, AppState>,
    task_ids: Vec<String>,
) -> Result<Vec<Snapshot>, String> {
    let engine = Arc::clone(&state.engine);
    tauri::async_runtime::spawn_blocking(move || {
        task_ids
            .into_iter()
            .take(200)
            .filter_map(|id| {
                engine.snapshot(&id).map(|(state, result)| Snapshot {
                    task_id: id,
                    state,
                    result,
                })
            })
            .collect()
    })
    .await
    .map_err(|e| e.to_string())
}

/// Cancels every task and quits. The window asks first.
#[tauri::command]
pub(crate) async fn quit_app(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    crate::quit_after_cancel(&app, &state.engine).await;
    Ok(())
}

// ---- API keys ----

#[tauri::command]
pub(crate) fn key_statuses() -> Vec<KeyStatus> {
    keys::statuses(&mandor_adapters::HostEnv::from_process())
}

#[tauri::command]
pub(crate) fn save_key(state: State<'_, AppState>, var: String, key: String) -> Result<(), String> {
    keys::save(&var, &key)?;
    state.engine.reload(&state.config().settings);
    Ok(())
}

#[tauri::command]
pub(crate) fn delete_key(state: State<'_, AppState>, var: String) -> Result<(), String> {
    keys::delete(&var)?;
    state.engine.reload(&state.config().settings);
    Ok(())
}

/// CLIs the user can turn on as experimental adapters.
#[tauri::command]
pub(crate) fn experimental_clis() -> Vec<(CliId, &'static str)> {
    CliId::ALL
        .iter()
        .filter(|c| mandor_adapters::adapter_for(**c).is_ok_and(|a| a.experimental()))
        .map(|c| (*c, c.display_name()))
        .collect()
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
        .unwrap_or_default()
}
