//! The tray icon: open the window, how many tasks run, pause the queue, quit. A left
//! click opens the window.

use mandor_core::tr;
use tauri::menu::{CheckMenuItem, Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

use crate::AppState;
use crate::engine::Counts;

const OPEN: &str = "open";
const COUNT: &str = "count";
const PAUSE: &str = "pause";
const QUIT: &str = "quit";

/// Menu items that change while the app runs.
pub(crate) struct TrayItems {
    open: MenuItem<Wry>,
    count: MenuItem<Wry>,
    pause: CheckMenuItem<Wry>,
    quit: MenuItem<Wry>,
}

impl std::fmt::Debug for TrayItems {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("TrayItems")
    }
}

pub(crate) fn create(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, OPEN, open_text(), true, None::<&str>)?;
    let count = MenuItem::with_id(
        app,
        COUNT,
        count_text(Counts::default()),
        false,
        None::<&str>,
    )?;
    let pause = CheckMenuItem::with_id(app, PAUSE, pause_text(), true, false, None::<&str>)?;
    let quit = MenuItem::with_id(app, QUIT, quit_text(), true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &count, &pause, &quit])?;
    app.manage(TrayItems {
        open,
        count,
        pause: pause.clone(),
        quit,
    });

    let mut builder = TrayIconBuilder::with_id("main")
        .tooltip("Mandor")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| match event.id().as_ref() {
            OPEN => crate::show_main_window(app),
            PAUSE => {
                let paused = pause.is_checked().unwrap_or(false);
                app.state::<AppState>().engine.set_paused(app, paused);
            }
            QUIT => crate::request_quit(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                crate::show_main_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

pub(crate) fn open_text() -> &'static str {
    tr("Open Mandor", "Buka Mandor")
}

pub(crate) fn pause_text() -> &'static str {
    tr("Pause the queue", "Jeda antrean")
}

pub(crate) fn quit_text() -> &'static str {
    tr("Quit", "Keluar")
}

pub(crate) fn count_text(c: Counts) -> String {
    let plural = if c.running == 1 { "" } else { "s" };
    match (c.running, c.queued) {
        (0, 0) => tr!("No tasks running", "Tidak ada tugas berjalan"),
        (r, 0) => tr!("{r} task{plural} running", "{r} tugas berjalan"),
        (r, q) => tr!(
            "{r} task{plural} running, {q} queued",
            "{r} tugas berjalan, {q} antre"
        ),
    }
}

/// Writes the menu again after the language changed.
pub(crate) fn relabel(app: &AppHandle) {
    if let Some(items) = app.try_state::<TrayItems>() {
        let _ = items.open.set_text(open_text());
        let _ = items.pause.set_text(pause_text());
        let _ = items.quit.set_text(quit_text());
    }
    show_counts(app, app.state::<AppState>().engine.counts());
}

/// Updates the task count, the pause check and the tooltip.
pub(crate) fn show_counts(app: &AppHandle, c: Counts) {
    if let Some(items) = app.try_state::<TrayItems>() {
        let _ = items.count.set_text(count_text(c));
        let _ = items.pause.set_checked(c.paused);
    }
    if let Some(tray) = app.tray_by_id("main") {
        let tip = if c.running + c.queued == 0 {
            "Mandor".to_string()
        } else {
            format!("Mandor: {}", count_text(c))
        };
        let _ = tray.set_tooltip(Some(tip));
    }
}
