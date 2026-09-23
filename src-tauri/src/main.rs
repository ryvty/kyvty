#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod cmd;
mod game;
mod state;

use state::AppState;
use tauri::{Emitter, Manager};

/// A `.mrpack` passed on the command line (file association or drag onto exe).
fn mrpack_arg(args: &[String]) -> Option<String> {
    args.iter()
        .skip(1)
        .find(|a| a.to_lowercase().ends_with(".mrpack"))
        .cloned()
}

fn data_dir() -> std::path::PathBuf {
    if let Ok(dir) = std::env::var("DOZA_HOME") {
        return dir.into();
    }
    let base = std::env::var_os("APPDATA")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".local/share"))
        })
        .unwrap_or_else(|| ".".into());
    base.join(".doza")
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.show();
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
            if let Some(p) = mrpack_arg(&args) {
                let _ = app.emit("open-mrpack", p);
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(AppState::new(data_dir()))
        .setup(|app| {
            let args: Vec<String> = std::env::args().collect();
            if let Some(p) = mrpack_arg(&args) {
                let handle = app.handle().clone();
                // Give the UI a moment to subscribe.
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
                    let _ = handle.emit("open-mrpack", p);
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            cmd::app_info,
            cmd::settings_get,
            cmd::settings_set,
            cmd::versions_list,
            cmd::loader_versions,
            cmd::instances_list,
            cmd::instance_create,
            cmd::instance_update,
            cmd::instance_delete,
            cmd::instance_launch,
            cmd::instance_kill,
            cmd::instance_logs,
            cmd::open_folder,
            cmd::open_url,
            cmd::accounts_list,
            cmd::account_login,
            cmd::account_select,
            cmd::account_remove,
            cmd::skin_lookup,
            cmd::mods_list,
            cmd::mod_toggle,
            cmd::mod_remove,
            cmd::modrinth_search,
            cmd::modrinth_project,
            cmd::modrinth_versions,
            cmd::modrinth_install,
            cmd::modpack_install,
            cmd::mrpack_import,
            cmd::pick_mrpack,
            cmd::pick_java,
            cmd::mods_check_updates,
            cmd::mods_apply_update,
            cmd::java_detect,
            cmd::window_ready,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Doza");
}
