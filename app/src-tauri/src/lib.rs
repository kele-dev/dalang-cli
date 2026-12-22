//! Mandor, the desktop app of Mandor Dev.
//!
//! The app is the engine that always runs: the window and (from v0.4) the `mandor` CLI
//! hand tasks to it, and it runs the workers with the same crates as the CLI
//! (`mandor-runner`, `mandor-adapters`, `mandor-core`). This crate holds only the window,
//! the tray and the commands the window calls.

mod commands;
mod tray;

use tauri::Manager;

/// Starts the app. Called from `main.rs`.
pub fn run() {
    let app = tauri::Builder::default()
        // A second start (for example from the Start menu) shows the running window.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main_window(app);
        }))
        .setup(|app| {
            tray::create(app.handle())?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::workers_report,
        ])
        .build(tauri::generate_context!());

    match app {
        Ok(app) => app.run(|_app, _event| {}),
        Err(e) => {
            eprintln!("Mandor could not start: {e}");
            std::process::exit(1);
        }
    }
}

/// Shows, restores and focuses the main window.
pub(crate) fn show_main_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}
