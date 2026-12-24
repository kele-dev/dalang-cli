//! The terminal panel: the folder's main agent (Claude Code or Codex) running in a
//! pseudo-terminal inside the window, typed in by the user.
//!
//! The window sends only what the user typed or pasted (`terminal_input`); nothing in the
//! app writes to a session by itself, presses Enter, or reads the output. The output goes
//! to the window as it is.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use mandor_term::{Terminal, plan};
use serde::Serialize;
use tauri::State;
use tauri::ipc::Channel;

use crate::AppState;

/// The open sessions, by id.
#[derive(Debug, Default)]
pub(crate) struct TermHub {
    next: AtomicU32,
    sessions: Mutex<HashMap<u32, Arc<Terminal>>>,
}

impl TermHub {
    fn get(&self, id: u32) -> Result<Arc<Terminal>, String> {
        self.sessions
            .lock()
            .map_err(|_| "terminal rusak".to_string())?
            .get(&id)
            .cloned()
            .ok_or_else(|| "terminal ini sudah ditutup".to_string())
    }

    /// Sessions whose program still runs.
    pub fn live(&self) -> usize {
        self.sessions
            .lock()
            .map(|s| s.values().filter(|t| !t.has_exited()).count())
            .unwrap_or(0)
    }

    /// Ends every session (when the app quits).
    pub fn close_all(&self) {
        if let Ok(mut s) = self.sessions.lock() {
            for t in s.values() {
                t.kill();
            }
            s.clear();
        }
    }
}

/// What the window gets from a session.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum TermEvent {
    Output { data: String },
    Exit { code: Option<u32> },
}

#[derive(Debug, Serialize)]
pub(crate) struct TermInfo {
    id: u32,
    cli: &'static str,
    cli_name: &'static str,
    auth: &'static str,
}

/// Starts the main agent of the folder's Tim in the folder.
#[tauri::command]
pub(crate) fn terminal_open(
    state: State<'_, AppState>,
    project: String,
    cols: u16,
    rows: u16,
    on_event: Channel<TermEvent>,
) -> Result<TermInfo, String> {
    let (main, host) = {
        let c = state.config();
        let p = c.project(&project).ok_or("Buka folder proyeknya dulu")?;
        let team_id = p
            .team_id
            .clone()
            .ok_or("Folder ini belum punya Tim. Pilih atau susun Tim dulu")?;
        let team = c.team(&team_id).ok_or("Tim folder ini sudah dihapus")?;
        (team.main.clone(), crate::engine::host_env(&c.settings))
    };
    let spec = plan(
        main.cli,
        main.auth,
        &host,
        &PathBuf::from(&project),
        cols,
        rows,
    )?;
    let out = on_event.clone();
    let terminal = Terminal::spawn(
        &spec,
        move |data| {
            let _ = out.send(TermEvent::Output { data });
        },
        move |code| {
            let _ = on_event.send(TermEvent::Exit { code });
        },
    )?;
    let id = state.terms.next.fetch_add(1, Ordering::Relaxed) + 1;
    state
        .terms
        .sessions
        .lock()
        .map_err(|_| "terminal rusak".to_string())?
        .insert(id, Arc::new(terminal));
    Ok(TermInfo {
        id,
        cli: main.cli.as_str(),
        cli_name: main.cli.display_name(),
        auth: main.auth.as_str(),
    })
}

/// What the user typed or pasted in the panel, as it is.
#[tauri::command]
pub(crate) fn terminal_input(
    state: State<'_, AppState>,
    id: u32,
    data: String,
) -> Result<(), String> {
    state.terms.get(id)?.write_input(data.as_bytes())
}

#[tauri::command]
pub(crate) fn terminal_resize(
    state: State<'_, AppState>,
    id: u32,
    cols: u16,
    rows: u16,
) -> Result<(), String> {
    state.terms.get(id)?.resize(cols, rows)
}

/// Ends the program and forgets the session.
#[tauri::command]
pub(crate) fn terminal_close(state: State<'_, AppState>, id: u32) {
    let removed = state
        .terms
        .sessions
        .lock()
        .ok()
        .and_then(|mut s| s.remove(&id));
    if let Some(t) = removed {
        t.kill();
    }
}
