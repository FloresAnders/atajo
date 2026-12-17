use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

use crate::state::{AppState, Snapshot};

struct TrayHandle {
    toggle: MenuItem<Wry>,
}

pub fn build(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Abrir Atajo", true, None::<&str>)?;
    let toggle = MenuItem::with_id(app, "toggle", "Pausar todo", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Salir de Atajo", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[&open, &toggle, &PredefinedMenuItem::separator(app)?, &quit],
    )?;

    let mut builder = TrayIconBuilder::with_id("main")
        .tooltip("Atajo")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show_main(app),
            "toggle" => app.state::<AppState>().engine.toggle_paused(),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;

    app.manage(TrayHandle { toggle });
    Ok(())
}

pub fn refresh(app: &AppHandle, snapshot: &Snapshot) {
    let paused = snapshot.status.paused;
    if let Some(tray) = app.tray_by_id("main") {
        let tooltip = if paused {
            "Atajo — En pausa"
        } else {
            "Atajo — Activo"
        };
        let _ = tray.set_tooltip(Some(tooltip));
    }
    if let Some(handle) = app.try_state::<TrayHandle>() {
        let label = if paused {
            "Reanudar todo"
        } else {
            "Pausar todo"
        };
        let _ = handle.toggle.set_text(label);
    }
}

fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}
