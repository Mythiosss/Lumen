#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;

use commands::AppState;
use std::collections::HashMap;
use std::sync::Mutex;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

const TRAY: &str = "lumen-tray";

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

/// Adds or removes the tray icon used by "close to tray".
pub fn set_tray(app: &AppHandle, on: bool) -> tauri::Result<()> {
    if !on {
        app.remove_tray_by_id(TRAY);
        return Ok(());
    }
    if app.tray_by_id(TRAY).is_some() {
        return Ok(());
    }
    let menu = Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "show", "Show Lumen", true, None::<&str>)?,
            &MenuItem::with_id(app, "quit", "Quit Lumen", true, None::<&str>)?,
        ],
    )?;
    let mut tray = TrayIconBuilder::with_id(TRAY)
        .tooltip("Lumen")
        .menu(&menu)
        .on_menu_event(|app, e| match e.id.as_ref() {
            "show" => show_main(app),
            "quit" => app.exit(0),
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

pub fn open_window(app: &AppHandle, label: &str) -> tauri::Result<()> {
    WebviewWindowBuilder::new(app, label, WebviewUrl::App("index.html".into()))
        .title("Lumen")
        .inner_size(1100.0, 760.0)
        .min_inner_size(640.0, 480.0)
        .decorations(false)
        .build()?;
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--autostart"]),
        ))
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))?;
            }
            let mut store = lumen_core::store::Store::load(&dir, &lumen_core::secrets::OsKeyring);
            if store.apply_retention(lumen_core::net::now_ms()) > 0 {
                let _ = store.save_convs();
            }
            lumen_core::net::set_logging(store.settings.privacy.network_log);
            let general = store.settings.general.clone();
            app.manage(AppState {
                store: Mutex::new(store),
                running: Mutex::new(HashMap::new()),
                creds: Box::new(lumen_core::secrets::OsKeyring),
            });
            let handle = app.handle().clone();
            if general.close_to_tray {
                set_tray(&handle, true)?;
            }
            let autostarted = std::env::args().any(|a| a == "--autostart");
            if !(autostarted && general.start_hidden && general.close_to_tray) {
                show_main(&handle);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            let WindowEvent::CloseRequested { api, .. } = event else {
                return;
            };
            if window.label() != "main" {
                return;
            }
            let app = window.app_handle();
            let state = app.state::<AppState>();
            let general = state.store.lock().unwrap().settings.general.clone();
            if general.close_to_tray {
                api.prevent_close();
                let _ = window.hide();
            } else if general.confirm_exit && !state.running.lock().unwrap().is_empty() {
                api.prevent_close();
                let _ = app.emit_to("main", "app:confirm-quit", ());
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::bootstrap,
            commands::settings_update,
            commands::settings_reset,
            commands::preset_get,
            commands::provider_save,
            commands::provider_delete,
            commands::provider_duplicate,
            commands::models_fetch,
            commands::provider_test,
            commands::chat_send,
            commands::chat_stop,
            commands::chat_update,
            commands::chat_delete,
            commands::data_info,
            commands::data_export,
            commands::data_import,
            commands::data_backup,
            commands::data_restore,
            commands::data_clear_history,
            commands::data_clear_cache,
            commands::data_delete_all,
            commands::data_open_folder,
            commands::credentials_clear,
            commands::netlog_get,
            commands::netlog_clear,
            commands::about,
            commands::window_new,
            commands::app_quit,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Lumen");
}
