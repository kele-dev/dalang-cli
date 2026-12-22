//! The tray icon: open the window, how many tasks run, pause the queue, quit. A left
//! click opens the window.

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
    count: MenuItem<Wry>,
    pause: CheckMenuItem<Wry>,
}

impl std::fmt::Debug for TrayItems {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("TrayItems")
    }
}

pub(crate) fn create(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, OPEN, "Buka Mandor", true, None::<&str>)?;
    let count = MenuItem::with_id(
        app,
        COUNT,
        count_text(Counts::default()),
        false,
        None::<&str>,
    )?;
    let pause = CheckMenuItem::with_id(app, PAUSE, "Jeda antrean", true, false, None::<&str>)?;
    let quit = MenuItem::with_id(app, QUIT, "Keluar", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &count, &pause, &quit])?;
    app.manage(TrayItems {
        count,
        pause: pause.clone(),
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

fn count_text(c: Counts) -> String {
    match (c.running, c.queued) {
        (0, 0) => "Tidak ada tugas berjalan".to_string(),
        (r, 0) => format!("{r} tugas berjalan"),
        (r, q) => format!("{r} tugas berjalan, {q} antre"),
    }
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
