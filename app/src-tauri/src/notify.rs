//! Windows notifications for a task that needs the user, or has ended, while the window is
//! not in front. A task from MCP notifies only when the user must act, because the main CLI
//! already gets its result. `ended` and `approval` hold the rules; `show` checks the rest
//! and shows the toast.

use std::path::Path;

use mandor_core::{ApplyState, ApprovalKind, RunStatus, WorkerResult};
use tauri::AppHandle;
#[cfg(windows)]
use tauri::{Emitter, Manager};

#[cfg(windows)]
use crate::AppState;
use crate::engine::TaskInfo;

/// Event that asks the window to open a task, after its notification was clicked.
pub(crate) const EVENT_OPEN_TASK: &str = "mandor://open-task";

/// The app id the installer sets on the Start menu shortcut. A build that was never
/// installed has no such shortcut, so its notifications do not show.
#[cfg(windows)]
const APP_ID: &str = "dev.kele.mandor";

/// The most `char`s of the goal the notification shows on its first line.
const GOAL_CHARS: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Notice {
    pub title: &'static str,
    pub line1: String,
    pub line2: String,
}

/// The notice for an ended task, or `None` when the rules do not notify.
/// `approve_mode`: the task's folder has the write mode "Tulis dengan persetujuan".
pub(crate) fn ended(info: &TaskInfo, result: &WorkerResult, approve_mode: bool) -> Option<Notice> {
    if matches!(result.status, RunStatus::Cancelled) {
        return None;
    }
    let from_mcp = info.origin == "mcp";
    let waiting = matches!(
        result.write.as_ref().map(|w| w.state),
        Some(ApplyState::Pending | ApplyState::Conflict)
    );
    let title = if waiting {
        if from_mcp && !approve_mode {
            return None;
        }
        "Perubahan menunggu persetujuanmu"
    } else if from_mcp {
        return None;
    } else {
        match result.status {
            RunStatus::Ok => "Tugas selesai",
            RunStatus::Timeout => "Tugas kehabisan waktu",
            _ => "Tugas gagal",
        }
    };
    Some(notice(title, info, ""))
}

/// The notice for a request that waits for the user's answer in the window.
pub(crate) fn approval(info: &TaskInfo, kind: ApprovalKind) -> Notice {
    let what = match kind {
        ApprovalKind::Command => "ingin menjalankan perintah",
        ApprovalKind::FileChange => "ingin mengubah file",
    };
    notice("Tugas butuh izinmu", info, &format!(" · {what}"))
}

fn notice(title: &'static str, info: &TaskInfo, suffix: &str) -> Notice {
    Notice {
        title,
        line1: goal_line(&info.goal),
        line2: format!(
            "{} · {}{suffix}",
            agent_label(info),
            folder_label(&info.project)
        ),
    }
}

/// The first non-blank line of the goal, control characters as spaces, cut to
/// `GOAL_CHARS` with `…` when longer.
fn goal_line(goal: &str) -> String {
    let first = goal.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let spaced: String = first
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let clean = spaced.trim();
    let mut out: String = clean.chars().take(GOAL_CHARS).collect();
    if clean.chars().count() > GOAL_CHARS {
        out.push('…');
    }
    out
}

fn agent_label(info: &TaskInfo) -> String {
    if info.origin == "mcp" {
        format!("{} lewat MCP", info.agent)
    } else {
        format!("@{}", info.agent)
    }
}

/// The last component of the folder, or the whole path when there is none.
fn folder_label(project: &str) -> String {
    Path::new(project)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| project.to_string())
}

/// Shows the notice unless it is muted, the app is closing or the main window is in
/// front. The toast is built on a blocking thread; an error is ignored, so a missing
/// notification never disturbs the task.
#[cfg(windows)]
pub(crate) fn show(app: &AppHandle, info: &TaskInfo, notice: Notice) {
    let state = app.state::<AppState>();
    let muted = state.config().settings.mute_notifications;
    if muted || state.engine.is_closing() || main_window_in_front(app) {
        return;
    }
    let app = app.clone();
    let project = info.project.clone();
    let task_id = info.task_id.clone();
    tauri::async_runtime::spawn_blocking(move || toast(&app, &notice, project, task_id));
}

#[cfg(not(windows))]
pub(crate) fn show(_app: &AppHandle, _info: &TaskInfo, _notice: Notice) {}

#[cfg(windows)]
fn main_window_in_front(app: &AppHandle) -> bool {
    app.get_webview_window("main").is_some_and(|w| {
        matches!(
            (w.is_visible(), w.is_minimized(), w.is_focused()),
            (Ok(true), Ok(false), Ok(true))
        )
    })
}

/// Shows the toast. A click opens the window and asks it to open the task.
#[cfg(windows)]
fn toast(app: &AppHandle, notice: &Notice, project: String, task_id: String) {
    let app = app.clone();
    let _ = tauri_winrt_notification::Toast::new(APP_ID)
        .title(notice.title)
        .text1(&notice.line1)
        .text2(&notice.line2)
        .on_activated(move |_| {
            crate::show_main_window(&app);
            let _ = app.emit(
                EVENT_OPEN_TASK,
                serde_json::json!({ "project": project, "task_id": task_id }),
            );
            Ok(())
        })
        .show();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Phase;
    use mandor_core::result::RESULT_SCHEMA;
    use mandor_core::write::{WRITE_SCHEMA, WriteOutcome};
    use mandor_core::{ApplyMode, AuthMode, CliId, SummarySource, Usage};

    fn info(origin: &'static str) -> TaskInfo {
        TaskInfo {
            task_id: "t1".into(),
            project: r"C:\Users\ana\proyek\mandor".into(),
            team_id: "team".into(),
            agent: "reviewer".into(),
            cli: "claude".into(),
            cli_name: "Claude Code",
            auth: "subscription".into(),
            model: None,
            kind: "review".into(),
            goal: "Periksa kode".into(),
            scope: vec![],
            apply: None,
            accept: None,
            phase: Phase::Done,
            result: None,
            origin,
        }
    }

    fn outcome(state: ApplyState) -> WriteOutcome {
        WriteOutcome {
            schema: WRITE_SCHEMA.into(),
            apply_mode: ApplyMode::Manual,
            state,
            held: None,
            scope: vec![],
            base: "HEAD".into(),
            repo_root: String::new(),
            prefix: String::new(),
            files: vec![],
            accept: None,
            setup: None,
            updated_at: None,
            note: None,
        }
    }

    fn result(status: RunStatus, state: Option<ApplyState>) -> WorkerResult {
        WorkerResult {
            schema: RESULT_SCHEMA.into(),
            task_id: "t1".into(),
            cli: CliId::Claude,
            model: None,
            auth_mode: AuthMode::Subscription,
            status,
            error: None,
            summary: String::new(),
            summary_source: SummarySource::None,
            final_text: None,
            session_id: None,
            files_changed: vec![],
            warnings: vec![],
            usage: Usage::default(),
            exit: None,
            started_at: String::new(),
            finished_at: String::new(),
            duration_ms: 0,
            write: state.map(outcome),
        }
    }

    fn title(n: Option<Notice>) -> Option<&'static str> {
        n.map(|n| n.title)
    }

    #[test]
    fn approval_notifies_both_origins() {
        for origin in ["app", "mcp"] {
            let n = approval(&info(origin), ApprovalKind::Command);
            assert_eq!(n.title, "Tugas butuh izinmu");
        }
        let app = approval(&info("app"), ApprovalKind::Command);
        assert_eq!(app.line2, "@reviewer · mandor · ingin menjalankan perintah");
        let mut task = info("mcp");
        task.agent = "claude".into();
        let mcp = approval(&task, ApprovalKind::FileChange);
        assert_eq!(mcp.line2, "claude lewat MCP · mandor · ingin mengubah file");
    }

    #[test]
    fn changes_waiting_notify_from_window_and_from_mcp_only_in_approve_mode() {
        for state in [ApplyState::Pending, ApplyState::Conflict] {
            let r = result(RunStatus::Ok, Some(state));
            let t = Some("Perubahan menunggu persetujuanmu");
            assert_eq!(title(ended(&info("app"), &r, false)), t);
            assert_eq!(title(ended(&info("app"), &r, true)), t);
            assert_eq!(title(ended(&info("mcp"), &r, false)), None);
            assert_eq!(title(ended(&info("mcp"), &r, true)), t);
        }
    }

    #[test]
    fn ok_notifies_window_only() {
        let r = result(RunStatus::Ok, None);
        assert_eq!(title(ended(&info("app"), &r, false)), Some("Tugas selesai"));
        assert_eq!(title(ended(&info("mcp"), &r, true)), None);
        let applied = result(RunStatus::Ok, Some(ApplyState::Applied));
        assert_eq!(
            title(ended(&info("app"), &applied, false)),
            Some("Tugas selesai")
        );
        assert_eq!(title(ended(&info("mcp"), &applied, true)), None);
    }

    #[test]
    fn failures_notify_window_only() {
        let cases = [
            (RunStatus::Failed, "Tugas gagal"),
            (RunStatus::Timeout, "Tugas kehabisan waktu"),
            (RunStatus::Denied, "Tugas gagal"),
            (RunStatus::Unavailable, "Tugas gagal"),
        ];
        for (status, t) in cases {
            let r = result(status, None);
            assert_eq!(title(ended(&info("app"), &r, false)), Some(t));
            assert_eq!(title(ended(&info("mcp"), &r, true)), None);
        }
    }

    #[test]
    fn cancelled_never_notifies() {
        for state in [None, Some(ApplyState::Pending), Some(ApplyState::Conflict)] {
            let r = result(RunStatus::Cancelled, state);
            assert_eq!(title(ended(&info("app"), &r, true)), None);
            assert_eq!(title(ended(&info("mcp"), &r, true)), None);
        }
    }

    #[test]
    fn changes_row_wins_over_ok_and_failures() {
        let ok = result(RunStatus::Ok, Some(ApplyState::Pending));
        let failed = result(RunStatus::Failed, Some(ApplyState::Pending));
        let timeout = result(RunStatus::Timeout, Some(ApplyState::Pending));
        for r in [ok, failed, timeout] {
            assert_eq!(
                title(ended(&info("app"), &r, false)),
                Some("Perubahan menunggu persetujuanmu")
            );
        }
    }

    #[test]
    fn goal_line_skips_blank_lines_and_replaces_control_characters() {
        let mut t = info("app");
        t.goal = "\n  \n\tPeriksa\u{7}kode\nbaris kedua".into();
        assert_eq!(approval(&t, ApprovalKind::Command).line1, "Periksa kode");
    }

    #[test]
    fn long_goal_is_cut_to_100_chars_with_an_ellipsis() {
        let mut t = info("app");
        t.goal = "é".repeat(101);
        let n = approval(&t, ApprovalKind::Command);
        assert_eq!(n.line1, format!("{}…", "é".repeat(100)));
    }

    #[test]
    fn goal_of_exactly_100_chars_is_not_cut() {
        let mut t = info("app");
        t.goal = "é".repeat(100);
        let n = approval(&t, ApprovalKind::Command);
        assert_eq!(n.line1, "é".repeat(100));
    }

    #[test]
    fn folder_is_the_last_component() {
        assert_eq!(folder_label(r"C:\Users\ana\proyek\mandor"), "mandor");
        assert_eq!(folder_label("/home/ana/mandor/"), "mandor");
        assert_eq!(folder_label("C:\\"), "C:\\");
    }
}
